//! Apps that are never suggested for removal.

#![allow(clippy::unwrap_used)]

use griddo_core::{
    matcher::AppFacts,
    protect::{OwnProtections, Protection, Protections},
};
use griddo_simulator::SimulatedIphone;

const GAMES: &[u32] = &[6014];

fn why(bundle_id: &str, name: &str, genres: &[u32]) -> Option<Protection> {
    Protections::default().of(AppFacts {
        bundle_id,
        name,
        genres,
    })
}

#[test]
fn protects_every_kind_that_griddo_promises() {
    for (bundle_id, name, genres, protection) in [
        ("com.example.a", "Aurora", &[6015][..], Protection::Bank),
        ("com.example.b", "Banco Horizonte", &[], Protection::Bank),
        ("com.example.c", "Senhas", &[6002], Protection::Password),
        (
            "com.google.Authenticator",
            "Authenticator",
            &[6002],
            Protection::Password,
        ),
        (
            "com.example.l",
            "Dois Fatores",
            &[6002],
            Protection::Password,
        ),
        (
            "com.example.m",
            "2-Step Codes",
            &[6002],
            Protection::Password,
        ),
        ("com.example.n", "Autenticação", &[], Protection::Password),
        ("ph.telegra.Telegraph", "Papo", &[], Protection::Message),
        ("com.example.d", "Papo", &[6005], Protection::Message),
        ("com.example.e", "gov.br", &[6002], Protection::Document),
        ("com.example.f", "CNH do Brasil", &[], Protection::Document),
        ("com.example.g", "e-Título", &[6002], Protection::Document),
        ("com.example.h", "Meu Convênio", &[6012], Protection::Health),
        ("com.example.i", "Clínica Vida", &[6020], Protection::Health),
        ("com.example.j", "Editor", &[6008], Protection::Media),
        ("notion.id", "Notion", &[6007], Protection::Media),
        ("com.example.k", "Minhas Notas", &[6007], Protection::Media),
    ] {
        assert_eq!(why(bundle_id, name, genres), Some(protection), "{name}");
    }
}

/// These join the word that would tell what they are to another one.
#[test]
fn recognizes_the_known_names_that_join_two_words() {
    for (name, protection) in [
        ("2FAS Auth", Protection::Password),
        ("FortiToken Mobile", Protection::Password),
        ("FreeOTP", Protection::Password),
        ("KeePassium", Protection::Password),
        ("CamScanner", Protection::Media),
        ("Noteshelf", Protection::Media),
    ] {
        assert_eq!(why("com.example.a", name, &[]), Some(protection), "{name}");
    }
}

/// The App Store gives each app a main genre and then some others.
#[test]
fn only_the_main_genre_makes_a_game() {
    let bank = why("com.example.a", "Banco Horizonte", &[6015, 6014]);
    assert_eq!(bank, Some(Protection::Bank));
    let game = why("com.example.b", "Banco Imobiliário", &[6014, 6015]);
    assert_eq!(game, None);
}

#[test]
fn a_document_with_a_wallet_in_the_name_is_a_document() {
    let name = "Carteira Digital de Trânsito";
    let reason = why("com.example.cdt", name, &[]);
    assert_eq!(reason, Some(Protection::Document));
}

#[test]
fn leaves_alone_what_only_looks_like_one_of_them() {
    for (bundle_id, name, genres) in [
        ("com.example.a", "Corrida Neon", GAMES),
        ("com.example.b", "Banco Imobiliário", GAMES),
        ("com.example.c", "Internet Rápida", &[6002]),
        ("com.example.d", "Entrega Rápida", &[6023]),
        ("com.burbn.instagram", "Instagram", &[6008]),
        ("com.facebook.Facebook", "Facebook", &[6005]),
        ("com.openai.chat", "ChatGPT", &[6007]),
    ] {
        assert_eq!(why(bundle_id, name, genres), None, "{name}");
    }
}

#[test]
fn the_person_can_protect_more_but_never_less() {
    let own = OwnProtections {
        bundle_ids: ["com.example.farm".to_owned()].into(),
        words: vec!["receitas".to_owned()],
    };
    let protections = Protections::new(&own);
    let why = |bundle_id, name, genres| {
        protections.of(AppFacts {
            bundle_id,
            name,
            genres,
        })
    };

    let chosen = Some(Protection::Chosen);
    assert_eq!(why("com.example.farm", "Fazenda", GAMES), chosen);
    assert_eq!(why("com.example.cook", "Receitas da Vó", &[]), chosen);
    assert_eq!(why("com.example.x", "Outro", &[]), None);
    let bank = why("com.example.bank", "Aurora", &[6015]);
    assert_eq!(bank, Some(Protection::Bank));
}

#[tokio::test]
async fn protects_the_right_apps_of_the_demonstration() {
    use griddo_core::device::{AppSource, DeviceSession};
    let iphone = SimulatedIphone::demo(std::time::Duration::ZERO);
    let protections = Protections::default();

    let apps = iphone.apps().await.unwrap();
    let mut free: Vec<&str> = apps
        .iter()
        .filter(|app| app.source == AppSource::User)
        .filter(|app| protections.of(*app).is_none())
        .map(|app| app.name.as_str())
        .collect();
    free.sort_unstable();

    for name in ["Banco Aurora", "WhatsApp", "Documento Digital", "Notion"] {
        assert!(!free.contains(&name), "{name}");
    }
    for name in ["Corrida Neon", "Fazenda Feliz", "Netflix", "Uber"] {
        assert!(free.contains(&name), "{name}");
    }
}
