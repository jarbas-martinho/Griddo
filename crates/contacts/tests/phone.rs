//! Phones of Brazil, and a few of other places. Every number is made up.

use griddo_contacts::{
    PhoneRules,
    phone::{Added, PhoneFix, PhoneReading, read},
};
use pretty_assertions::assert_eq;

fn fixed(number: &str, adds: Added) -> PhoneReading {
    PhoneReading::Fix(PhoneFix {
        number: number.to_owned(),
        adds,
        is_guess: false,
    })
}

fn guessed(number: &str, adds: Added) -> PhoneReading {
    PhoneReading::Fix(PhoneFix {
        number: number.to_owned(),
        adds,
        is_guess: true,
    })
}

fn check(rules: &PhoneRules, cases: &[(&str, PhoneReading)]) {
    for (text, expected) in cases {
        assert_eq!(&read(text, rules), expected, "{text}");
    }
}

#[test]
fn numbers_of_brazil() {
    let mobile = || fixed("+55 11 90000-1234", Added::Country);
    let ninth = || fixed("+55 11 98000-1234", Added::NinthDigit);
    check(
        &PhoneRules::default(),
        &[
            ("(11) 90000-1234", mobile()),
            ("11900001234", mobile()),
            ("011 90000-1234", mobile()),
            ("0 15 11 90000-1234", mobile()),
            ("0xx11 90000-1234", mobile()),
            ("0XX (11) 90000.1234", mobile()),
            ("55 11 90000-1234", mobile()),
            ("0055 11 90000-1234", mobile()),
            ("+55 (011) 90000-1234", mobile()),
            ("\u{202a}(11)\u{a0}90000\u{2011}1234\u{202c}", mobile()),
            ("+55 11 90000-1234", PhoneReading::Ready),
            ("+5511900001234", PhoneReading::Ready),
            ("(11) 3000-1234", fixed("+55 11 3000-1234", Added::Country)),
            // The area code 55 is not the country.
            ("55 3000-1234", fixed("+55 55 3000-1234", Added::Country)),
            ("55 90000-1234", fixed("+55 55 90000-1234", Added::Country)),
            ("(11) 8000-1234", ninth()),
            ("+55 11 8000-1234", ninth()),
            (
                "(11) 7000-1234",
                guessed("+55 11 97000-1234", Added::NinthDigit),
            ),
        ],
    );
}

#[test]
fn numbers_that_only_the_person_can_finish() {
    let rules = PhoneRules::default();
    for text in ["90000-1234", "8000-1234", "3100-1234", "+55 90000-1234"] {
        assert_eq!(read(text, &rules), PhoneReading::NoAreaCode, "{text}");
    }
    let rules = PhoneRules {
        area_code: Some("21".to_owned()),
        ..rules
    };
    let number = |number| guessed(number, Added::AreaCode);
    check(
        &rules,
        &[
            ("90000-1234", number("+55 21 90000-1234")),
            ("8000-1234", number("+55 21 98000-1234")),
            (
                "(11) 90000-1234",
                fixed("+55 11 90000-1234", Added::Country),
            ),
        ],
    );
    // An area that does not exist is as good as none.
    let rules = PhoneRules {
        area_code: Some("20".to_owned()),
        ..rules
    };
    assert_eq!(read("90000-1234", &rules), PhoneReading::NoAreaCode);
}

#[test]
fn services_stay_as_they_are() {
    for text in [
        "0800 000 1234",
        "0300 000 1234",
        "4004-0000",
        "3003-0000",
        "190",
        "*144",
        "*#06#",
    ] {
        let reading = read(text, &PhoneRules::default());
        assert_eq!(reading, PhoneReading::Service, "{text}");
    }
}

#[test]
fn what_is_not_clear_is_left_alone() {
    for text in [
        "",
        "  ",
        "sem número",
        "11 90000-1234 ramal 5",
        "11 90000-1234, 5",
        "11 3000-1234 / 3000-1235",
        "9090 11 90000-1234",
        "(20) 90000-1234",
        "(11) 70000-12345",
        "(11) 80000-1234",
        "+55 0800 000 1234",
        "+1 555 1",
        "+",
    ] {
        let reading = read(text, &PhoneRules::default());
        assert_eq!(reading, PhoneReading::Unknown, "{text}");
    }
}

#[test]
fn numbers_of_other_countries() {
    check(
        &PhoneRules::default(),
        &[
            ("+1 212 555 0123", PhoneReading::Ready),
            ("+351 912 345 678", PhoneReading::Ready),
            (
                "00351 912 345 678",
                guessed("+351 912 345 678", Added::Country),
            ),
        ],
    );
    let home = PhoneRules {
        region: "us".to_owned(),
        area_code: None,
    };
    check(
        &home,
        &[
            ("(212) 555-0123", fixed("+1 212-555-0123", Added::Country)),
            ("555-0123", PhoneReading::Unknown),
            ("911", PhoneReading::Service),
        ],
    );
    let nowhere = PhoneRules {
        region: "??".to_owned(),
        area_code: None,
    };
    assert_eq!(read("(212) 555-0123", &nowhere), PhoneReading::Unknown);
}
