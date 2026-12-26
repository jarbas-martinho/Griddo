//! Choosing an AI.

#![allow(clippy::unwrap_used)]

use griddo_ai::{AiError, AiSettings, ApiKey, connect, provider, providers};

fn with_address(address: &str) -> AiSettings {
    let mut settings = AiSettings {
        provider: "other".into(),
        ..AiSettings::default()
    };
    let address = (settings.provider.clone(), address.to_owned());
    settings.addresses = [address].into();
    settings
}

#[test]
fn every_provider_has_what_the_settings_need() {
    for provider in providers() {
        let settings = AiSettings::default();
        if provider.id == "other" {
            assert_eq!(settings.address(provider), Err(AiError::BadAddress));
        } else {
            assert!(provider.name.is_some());
            assert!(settings.address(provider).is_ok(), "{}", provider.id);
            assert_eq!(provider.key_page.is_some(), provider.needs_key);
        }
    }
    assert_eq!(AiSettings::default().provider, "anthropic");
    assert!(matches!(provider("x"), Err(AiError::UnknownProvider(_))));
}

#[test]
fn asks_for_a_key_only_when_it_is_needed() {
    let mut settings = AiSettings::default();
    assert_eq!(connect(&settings, None).unwrap_err(), AiError::NoKey);
    let key = ApiKey::new(" sk-123\n").unwrap();
    assert!(connect(&settings, Some(&key)).is_ok());

    settings.provider = "ollama".into();
    assert!(connect(&settings, None).is_ok());
    assert_eq!(ApiKey::new("  "), None);
}

#[test]
fn accepts_plain_http_only_nearby() {
    let other = provider("other").unwrap();
    for good in [
        "https://ai.example.com/v1/",
        "http://localhost:1234/v1",
        "http://127.0.0.1:8080",
        "http://192.168.0.10:11434/v1",
        "http://computador.local/v1",
        "http://[::1]:8080",
    ] {
        let address = with_address(good).address(other).unwrap();
        assert_eq!(address, good.trim_end_matches('/'));
    }
    for insecure in ["http://ai.example.com/v1", "http://8.8.8.8/v1"] {
        let address = with_address(insecure).address(other);
        assert_eq!(address, Err(AiError::InsecureAddress));
    }
    for bad in ["", "ai.example.com", "file:///etc/passwd", "ftp://a.b"] {
        let address = with_address(bad).address(other);
        assert_eq!(address, Err(AiError::BadAddress), "{bad}");
    }
}

#[test]
fn a_key_belongs_to_the_place_where_it_is_used() {
    let other = provider("other").unwrap();
    for (address, place) in [
        ("https://ai.example.com/v1", "@https://ai.example.com"),
        ("https://AI.example.com:443/v2/", "@https://ai.example.com"),
        ("https://ai.example:8443", "@https://ai.example:8443"),
        ("http://localhost:1234/v1", "@http://localhost:1234"),
        ("", ""),
        ("not an address", ""),
    ] {
        let name = with_address(address).key_name(other);
        assert_eq!(name, format!("other{place}"), "{address}");
    }

    let openai = provider("openai").unwrap();
    let mut settings = AiSettings::default();
    assert_eq!(settings.key_name(openai), "openai");
    for (address, name) in [
        ("https://api.openai.com/v2", "openai"),
        ("https://proxy.example/v1", "openai@https://proxy.example"),
    ] {
        settings.addresses = [("openai".to_owned(), address.to_owned())].into();
        assert_eq!(settings.key_name(openai), name);
    }
}

#[test]
fn never_prints_the_key() {
    let key = ApiKey::new("sk-secret").unwrap();
    let assistant = connect(&AiSettings::default(), Some(&key)).unwrap();
    let mut settings = with_address("https://ai.example.com/v1");
    let other = connect(&settings, Some(&key)).unwrap();
    settings.models = [("other".into(), "m".into())].into();

    let printed = format!("{key:?} {assistant:?} {other:?} {settings:?}");

    assert!(!printed.contains("secret"), "{printed}");
}

#[test]
fn a_question_about_people_goes_to_a_model_that_forgets() {
    let model = |settings: &AiSettings| {
        let people = settings.about_people()?;
        let own = provider(&people.provider)?;
        Ok(people.model(own).map(str::to_owned))
    };
    let with = |provider: &str, usual: &str, people: &str| AiSettings {
        provider: provider.to_owned(),
        models: [(provider.to_owned(), usual.to_owned())].into(),
        models_for_people: [(provider.to_owned(), people.to_owned())].into(),
        ..AiSettings::default()
    };
    let some = |model: &str| Ok(Some(model.to_owned()));

    assert_eq!(model(&AiSettings::default()), some("claude-sonnet-5-6"));
    let opus = "claude-opus-5-6";
    assert_eq!(
        model(&with("anthropic", opus, "")),
        some("claude-sonnet-5-6")
    );
    for keeper in [opus, "Claude-Fable-5-2", "claude-mythos-5"] {
        let settings = with("anthropic", "", keeper);
        assert_eq!(model(&settings), Err(AiError::KeepsData), "{keeper}");
    }
    let own = with("anthropic", opus, "claude-haiku-5-5");
    assert_eq!(model(&own), some("claude-haiku-5-5"));

    // An Ollama model with this ending runs in the computers of somebody else.
    let cloud = with("ollama", "gpt-oss:120b-cloud", "");
    assert_eq!(model(&cloud), Err(AiError::KeepsData));
    assert_eq!(model(&with("ollama", "gemma3", "")), some("gemma3"));
    assert_eq!(model(&with("openai", "", "")), Ok(None));
}
