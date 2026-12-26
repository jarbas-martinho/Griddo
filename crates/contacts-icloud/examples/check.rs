//! Tests the connection with a real iCloud account, or looks at a file of contacts, in a terminal.
//!
//!   cargo run -p griddo-contacts-icloud --example check                      enters and counts
//!   cargo run -p griddo-contacts-icloud --example check -- diagnosis         reads and counts
//!   cargo run -p griddo-contacts-icloud --example check -- file book.vcf     without an account
//!
//! It shows quantities, and never a name or a phone. The password is typed here, is not shown and
//! is not saved. Nothing is written, in the account or in this computer. The texts are in
//! Portuguese, like the other documents for who works on Griddo.

use std::{
    env, fs,
    io::{self, Write},
    process::ExitCode,
};

use griddo_contacts::{Card, CardFile, Diagnosis, PhoneRules};
use griddo_contacts_icloud::{AddressBook, AppPassword, ICloudError, Login, Options, Server};

#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
    let arguments: Vec<String> = env::args().skip(1).collect();
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    let result = match arguments[..] {
        [] => account(false).await,
        ["diagnosis"] => account(true).await,
        ["file", path] => file(path),
        _ => Err("Use sem nada, com \"diagnosis\" ou com \"file agenda.vcf\".".to_owned()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(problem) => {
            eprintln!("\n{problem}");
            ExitCode::FAILURE
        }
    }
}

async fn account(reads: bool) -> Result<(), String> {
    println!("Teste de conexão com os contatos do iCloud. Só lê: nada é gravado na conta.");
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
    let count = book.count().await.map_err(explained)?;
    println!("Cartões na conta, com contatos e listas: {count}");
    if reads {
        let contents = book.read().await.map_err(explained)?;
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

fn show(cards: &[Card], unreadable: usize) {
    let rules = PhoneRules {
        area_code: env::var("GRIDDO_CONTACTS_AREA_CODE")
            .ok()
            .filter(|code| !code.is_empty()),
        ..PhoneRules::default()
    };
    let numbers = Diagnosis::of(cards, &rules);
    println!();
    for (what, count) in [
        ("Contatos", numbers.contacts),
        ("Listas", numbers.lists),
        ("Cartões que o Griddo não entende", unreadable),
        ("Telefones", numbers.phones),
        ("Telefones para corrigir", numbers.phones_to_fix),
        ("Telefones sem DDD", numbers.phones_without_area_code),
        ("Telefones para alguém olhar", numbers.phones_unknown),
        ("Nomes para arrumar", numbers.names_to_fix),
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

fn explained(error: ICloudError) -> String {
    let what = match &error {
        ICloudError::WrongPassword => {
            "A Apple recusou o e-mail ou a senha de app. Confira se o e-mail é o principal da conta e se a senha de app não foi cancelada."
        }
        ICloudError::NotAllowed => "A conta não deixa ler os contatos.",
        ICloudError::Busy(_) => "A Apple pediu para esperar. Tente de novo mais tarde.",
        ICloudError::TimedOut => "A Apple demorou demais para responder.",
        ICloudError::Unreachable => "Não houve conexão. Confira a internet.",
        ICloudError::NoAddressBook => {
            "A conta não mostrou uma agenda. Confira se os Contatos do iCloud estão ligados."
        }
        ICloudError::Incomplete => "Só uma parte dos contatos veio, então o teste parou.",
        ICloudError::BadAddress => "O endereço do servidor não vale ou não é seguro.",
        _ => "A resposta não foi a esperada.",
    };
    format!("{what}\nCódigo: {} ({error})", error.code())
}
