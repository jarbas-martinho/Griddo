//! Tests the connection with a real iCloud account, or looks at a file of contacts, in a terminal.
//!
//!   cargo run -p griddo-contacts-icloud --example check                      enters and counts
//!   cargo run -p griddo-contacts-icloud --example check -- diagnosis         reads and counts
//!   cargo run -p griddo-contacts-icloud --example check -- file book.vcf     without an account
//!   cargo run -p griddo-contacts-icloud --example check -- write-test        changes one contact
//!
//! The first three show quantities, and never a name or a phone, and write nothing. The last one
//! is for an account of tests: it only changes the contact named [`MADE_UP`], after a yes, and
//! offers to take it back. The password is typed here, is not shown and is not saved. The texts
//! are in Portuguese, like the other documents for who works on Griddo.

use std::{
    env, fs,
    io::{self, Write},
    ops::ControlFlow,
    process::ExitCode,
};

use griddo_contacts::{
    Accepted, AccountError, Address, Card, CardFile, ChangeError, ChangePlan, Companies,
    ContactAccount, CopyStore, Diagnosis, Entry, Fields, Label, PhoneRules, StoredCard, Wanted,
    compare::Difference,
    suggestions,
    write::{Fate, Patience, write},
};
use griddo_contacts_icloud::{AddressBook, AppPassword, Login, Options, Server};
use time::OffsetDateTime;

/// The only contact that the writing test touches. It is not a choice, so that a slip of the
/// fingers never reaches somebody real.
const MADE_UP: &str = "griddo teste";

#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
    let arguments: Vec<String> = env::args().skip(1).collect();
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    let result = match arguments[..] {
        [] => count(false).await,
        ["diagnosis"] => count(true).await,
        ["file", path] => file(path),
        ["write-test"] => write_test().await,
        _ => Err(
            "Use sem nada, com \"diagnosis\", com \"file agenda.vcf\" ou com \"write-test\"."
                .to_owned(),
        ),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(problem) => {
            eprintln!("\n{problem}");
            ExitCode::FAILURE
        }
    }
}

async fn enter() -> Result<AddressBook, String> {
    println!("A senha se cria em https://account.apple.com, em \"Senhas específicas de apps\".\n");
    let email = ask("E-mail da conta Apple: ").map_err(|error| error.to_string())?;
    let password = rpassword::prompt_password("Senha específica de app (não aparece): ");
    let password = password.map_err(|error| format!("Não deu para ler a senha: {error}"))?;
    let password = AppPassword::new(&password).ok_or(
        "Isso não é uma senha específica de app, que tem 16 letras, como abcd-efgh-ijkl-mnop. Nada foi enviado.",
    )?;
    let login = Login { email, password };
    let server = match env::var("GRIDDO_CONTACTS_ADDRESS") {
        Ok(address) => Server::at(&address),
        Err(_) => Server::icloud(),
    };
    let book = AddressBook::open(server.map_err(explained)?, login, Options::default()).await;
    let book = book.map_err(explained)?;
    println!("\nA conexão funcionou.");
    Ok(book)
}

async fn count(reads: bool) -> Result<(), String> {
    println!("Teste de conexão com os contatos do iCloud. Só lê: nada é gravado na conta.");
    let book = enter().await?;
    let count = book.count().await.map_err(explained)?;
    println!("Cartões na conta, com contatos e listas: {count}");
    if reads {
        let contents = book.read(&|_, _| {}).await.map_err(explained)?;
        let cards: Vec<Card> = contents
            .cards
            .into_iter()
            .map(|stored| stored.card)
            .collect();
        show(&cards, contents.unreadable);
    }
    Ok(())
}

fn file(path: &str) -> Result<(), String> {
    let text = fs::read_to_string(path);
    let text = text.map_err(|error| format!("Não deu para ler o arquivo: {error}"))?;
    let file = CardFile::read(&text);
    show(&file.cards, file.broken);
    Ok(())
}

/// Changes the made-up contact and takes it back, asking before each time.
async fn write_test() -> Result<(), String> {
    println!("Teste de gravação nos contatos do iCloud. Use uma conta de testes.");
    println!("Ele só muda o contato chamado \"{MADE_UP}\", e só depois do seu sim.");
    let folder = env::var("GRIDDO_CONTACTS_COPIES").ok();
    let folder = folder.filter(|folder| !folder.is_empty()).ok_or(
        "Diga em GRIDDO_CONTACTS_COPIES em que pasta guardar a cópia do contato. Sem ela, nada é gravado.",
    )?;
    let copies = CopyStore::new(folder);
    let account = enter().await?;

    let contact = made_up(&account).await?;
    let fields = filled_in(&contact.card)?;
    let accepted = Accepted {
        card: &contact,
        wanted: Wanted::Fields {
            fields: &fields,
            region: "BR",
        },
    };
    let plan = ChangePlan::new(&[accepted]).map_err(|error| refused(&error))?;
    println!("\nO que vai mudar:");
    let Some(copy) = change(&account, &copies, &plan, "gravar").await? else {
        return Ok(());
    };

    println!(
        "\nConfira o contato no iPhone: a empresa, o endereço com bairro, as datas, a rede social, a foto e a lista. Depois, volte aqui."
    );
    let before = copies.read(account.owner(), &copy);
    let before = before.map_err(|error| refused(&error.into()))?;
    let now = made_up(&account).await?;
    let (plan, _) = ChangePlan::restore(&before, &[now]).map_err(|error| refused(&error))?;
    println!("O que muda ao desfazer:");
    change(&account, &copies, &plan, "desfazer").await?;
    Ok(())
}

/// The contact with its suggestions and one more thing of each kind, all made up. What it already
/// has stays.
fn filled_in(card: &Card) -> Result<Fields, String> {
    let mut card = card.clone();
    let suggestions = suggestions(&card, &rules(), &Companies::default());
    for suggestion in suggestions.iter().filter(|own| own.company.is_none()) {
        let accepted = card.accept(suggestion);
        accepted.map_err(|error| refused(&error.into()))?;
    }
    let entry = |label, value: &str| Entry {
        line: None,
        label,
        value: value.to_owned(),
    };
    let mut fields = Fields::of(&card);
    fields.nickname = "Teste".to_owned();
    fields.company = "Padaria Exemplo".to_owned();
    fields.department = "Doces".to_owned();
    fields.job = "Confeitaria".to_owned();
    fields.birthday = "--05-12".to_owned();
    fields.note = "Feito pelo teste do Griddo.\nSegunda linha.".to_owned();
    let recado = entry(Label::own("Recado"), "+55 11 3000-1234");
    fields.phones.push(recado);
    let work = entry(Label::known("Work"), "teste@example.com");
    fields.emails.push(work);
    let page = entry(Label::known("HomePage"), "https://example.com");
    fields.urls.push(page);
    let wedding = entry(Label::known("Anniversary"), "2010-03-09");
    fields.dates.push(wedding);
    let mother = entry(Label::known("Mother"), "Célia Exemplo");
    fields.related.push(mother);
    let profile = entry(Label::known("instagram"), "griddo.exemplo");
    fields.social.push(profile);
    let skype = entry(Label::known("Skype"), "griddo.exemplo");
    fields.messages.push(skype);
    fields.addresses.push(Address {
        line: None,
        label: Label::known("Work"),
        street: "Rua das Flores, 20\nSala 3".to_owned(),
        neighborhood: "Centro".to_owned(),
        city: "Campinas".to_owned(),
        state: "SP".to_owned(),
        postal_code: "13000-000".to_owned(),
        country: "Brasil".to_owned(),
    });
    Ok(fields)
}

/// Finds the made-up contact, and gives up unless there is exactly one.
async fn made_up(account: &AddressBook) -> Result<StoredCard, String> {
    let cards = account.read(&|_, _| {}).await.map_err(explained)?.cards;
    let is_it = |own: &StoredCard| {
        !own.card.is_list() && own.card.full_name().trim().to_lowercase() == MADE_UP
    };
    let mut found: Vec<StoredCard> = cards.into_iter().filter(is_it).collect();
    match (found.pop(), found.len()) {
        (Some(contact), 0) => Ok(contact),
        (None, _) => Err(format!(
            "Não há um contato chamado \"{MADE_UP}\". Crie-o no iPhone, com o telefone 11 90000-1234, uma foto e em uma lista, e espere um minuto."
        )),
        (Some(_), others) => Err(format!(
            "Há {} contatos chamados \"{MADE_UP}\". Deixe só um. Nada foi gravado.",
            others + 1
        )),
    }
}

/// Shows a plan, asks for a yes and writes it. Gives the copy, if something was sent.
async fn change(
    account: &AddressBook,
    copies: &CopyStore,
    plan: &ChangePlan,
    word: &str,
) -> Result<Option<String>, String> {
    for change in plan.changes() {
        show_differences(&change.differences());
    }
    let answer = ask(&format!(
        "\nDigite {word} para continuar, ou Enter para parar: "
    ));
    if answer.map_err(|error| error.to_string())? != word {
        println!("Nada foi gravado agora.");
        return Ok(None);
    }
    let approved = plan.approve(plan.fingerprint());
    let approved = approved.map_err(|error| refused(&error))?;
    let now = OffsetDateTime::now_utc();
    let go_on = |_| ControlFlow::Continue(());
    let report = write(account, copies, approved, Patience::default(), now, &go_on).await;
    let report = report.map_err(|error| refused(&error))?;
    if let Some(copy) = &report.copy {
        let folder = copies.folder_of(account.owner());
        println!(
            "\nCópia de como estava: {}",
            folder.join(&copy.id).display()
        );
    }
    for card in &report.cards {
        println!("{}", told(&card.fate));
        if let Fate::Adjusted { differences } = &card.fate {
            show_differences(differences);
        }
    }
    if let Some(error) = report.stopped_by {
        return Err(explained(error));
    }
    let is_written = |fate: &Fate| matches!(fate, Fate::Changed | Fate::Adjusted { .. });
    let is_written = report.cards.iter().all(|card| is_written(&card.fate));
    Ok(report.copy.filter(|_| is_written).map(|copy| copy.id))
}

fn show_differences(differences: &[Difference]) {
    for Difference {
        property,
        before,
        after,
    } in differences
    {
        println!("  {property}: {before:?} -> {after:?}");
    }
}

fn told(fate: &Fate) -> String {
    match fate {
        Fate::Changed => "Gravado, e a conta mostra o que foi aprovado.".to_owned(),
        Fate::Adjusted { .. } => {
            "Gravado, mas a conta guardou algo diferente do que foi aprovado (aprovado -> guardado):"
                .to_owned()
        }
        Fate::Unchanged { code } => format!("A conta recusou, e nada mudou. Código: {code}"),
        Fate::Overtaken => {
            "O contato mudou em outro lugar, e o Griddo não gravou por cima.".to_owned()
        }
        Fate::Gone => "O contato não está mais na conta.".to_owned(),
        Fate::NotTried => "Não chegou a ser enviado.".to_owned(),
        Fate::Unknown => {
            "Não dá para saber se gravou. Olhe o contato antes de tentar de novo.".to_owned()
        }
    }
}

fn refused(error: &ChangeError) -> String {
    format!(
        "O Griddo parou por segurança.\nCódigo: {} ({error})",
        error.code()
    )
}

fn rules() -> PhoneRules {
    PhoneRules {
        area_code: env::var("GRIDDO_CONTACTS_AREA_CODE")
            .ok()
            .filter(|code| !code.is_empty()),
        ..PhoneRules::default()
    }
}

fn show(cards: &[Card], unreadable: usize) {
    let numbers = Diagnosis::of(cards, &rules());
    println!();
    for (what, count) in [
        ("Contatos", numbers.contacts),
        ("Listas", numbers.lists),
        ("Cartões que o Griddo não entende", unreadable),
        ("Telefones", numbers.phones),
        ("Telefones para corrigir", numbers.phones_to_fix),
        ("  só sem o +55", numbers.phones_without_country),
        ("  sem o nono dígito", numbers.phones_without_ninth_digit),
        ("Telefones sem DDD", numbers.phones_without_area_code),
        ("Telefones para alguém olhar", numbers.phones_unknown),
        ("Nomes para arrumar", numbers.names_to_fix),
        ("Empresas escritas no nome", numbers.companies_in_names),
        ("Contatos sem nome", numbers.contacts_without_name),
        (
            "Contatos sem telefone nem e-mail",
            numbers.contacts_out_of_reach,
        ),
        (
            "Contatos que podem ser repetidos",
            numbers.contacts_repeated,
        ),
    ] {
        println!("{what}: {count}");
    }
}

fn ask(question: &str) -> io::Result<String> {
    print!("{question}");
    io::stdout().flush()?;
    let mut answer = String::new();
    io::stdin().read_line(&mut answer)?;
    Ok(answer.trim().to_owned())
}

fn explained(error: AccountError) -> String {
    let what = match &error {
        AccountError::WrongPassword => {
            "A Apple recusou o e-mail ou a senha de app. Confira se o e-mail é o principal da conta e se a senha de app não foi cancelada."
        }
        AccountError::NotAllowed => "A conta não deixa mexer nos contatos.",
        AccountError::Busy(_) => "A Apple pediu para esperar. Tente de novo mais tarde.",
        AccountError::TimedOut => "A Apple demorou demais para responder.",
        AccountError::Unreachable => "Não houve conexão. Confira a internet.",
        AccountError::NoAddressBook => {
            "A conta não mostrou uma agenda. Confira se os Contatos do iCloud estão ligados."
        }
        AccountError::Incomplete => "Só uma parte dos contatos veio, então o teste parou.",
        AccountError::BadAddress => "O endereço do servidor não vale ou não é seguro.",
        _ => "A resposta não foi a esperada.",
    };
    format!("{what}\nCódigo: {} ({error})", error.code())
}
