//! What fits on a screen.

use griddo_core::{
    grid::{Cell, GridSpec, Span},
    item::GridSize,
};
use plist::{Dictionary, Value};
use pretty_assertions::assert_eq;

fn cell(column: u8, row: u8, columns: u8, rows: u8) -> Option<Cell> {
    Some(Cell {
        column,
        row,
        span: Span::new(columns, rows),
    })
}

#[test]
fn the_defaults_match_the_limits_of_current_iphones() {
    let grid = GridSpec::default();

    assert_eq!(grid.page_slots(), 24);
    assert_eq!(grid.folder_page_slots(), 9);
    assert_eq!(grid.dock_capacity, 4);
    let slots = |size| grid.span(&size).unwrap().slots();
    assert_eq!(slots(GridSize::Icon), 1);
    assert_eq!(slots(GridSize::Small), 4);
    assert_eq!(slots(GridSize::Medium), 8);
    assert_eq!(slots(GridSize::Large), 16);
    assert_eq!(slots(GridSize::ExtraLarge), 24);
}

#[test]
fn apps_fill_the_places_beside_a_small_widget() {
    let grid = GridSpec::default();
    let sizes = [
        GridSize::Small,
        GridSize::Icon,
        GridSize::Icon,
        GridSize::Icon,
        GridSize::Icon,
        GridSize::Icon,
    ];

    assert_eq!(
        grid.arrange(&sizes),
        [
            cell(0, 0, 2, 2),
            cell(2, 0, 1, 1),
            cell(3, 0, 1, 1),
            cell(2, 1, 1, 1),
            cell(3, 1, 1, 1),
            cell(0, 2, 1, 1),
        ]
    );
}

#[test]
fn a_widget_starts_at_every_other_row_and_icons_give_way() {
    let grid = GridSpec::default();
    let arrange = |icons: usize, widget| {
        let mut sizes = vec![GridSize::Icon; icons];
        sizes.push(widget);
        grid.arrange(&sizes)
    };

    // It leaves no empty row above it, so one icon moves on and five stay before it.
    let one_icon = arrange(1, GridSize::Medium);
    assert_eq!(one_icon, [cell(0, 2, 1, 1), cell(0, 0, 4, 2)]);
    assert_eq!(arrange(5, GridSize::Medium)[5], cell(0, 2, 4, 2));
    assert_eq!(arrange(1, GridSize::Small)[1], cell(2, 0, 2, 2));
    assert_eq!(arrange(6, GridSize::Large)[6], cell(0, 2, 4, 4));
    assert_eq!(arrange(9, GridSize::Large)[9], None);
}

/// Screens that were sent to a real iPhone with iOS 27.3, and how it listed each one afterwards.
///
/// Each letter is one item. The small ones are icons, of apps and of folders. `S` to `U` are small
/// widgets, `M` to `O` are medium ones, alone or in a stack, and `L` is a large one.
#[test]
#[rustfmt::skip]
fn widgets_go_where_an_iphone_puts_them() {
    let measured = [
        // These told the rule.
        ("aMSN", "MaSN"), ("aMNS", "MNaS"), ("aSMN", "aSMN"), ("MaSN", "MaSN"), ("MaNS", "MNaS"),
        ("MSaN", "MSaN"), ("MSNa", "MSaN"), ("MNaS", "MNaS"), ("MNSa", "MNSa"), ("SaMN", "SaMN"),
        ("SMaN", "SaMN"), ("SMNa", "SaMN"), ("aM", "Ma"), ("aMb", "Mab"), ("abcdM", "Mabcd"),
        ("abcdMefgh", "Mabcdefgh"), ("abcdMef", "Mabcdef"), ("abcdefgMh", "abcdefghM"),
        ("abcdefghMij", "abcdefghMij"), ("abcdefgM", "abcdefgM"), ("aS", "aS"), ("abS", "abS"),
        ("abcdS", "abScd"), ("Sabcd", "Sabcd"), ("abScd", "abScd"), ("abcSdef", "abScdef"),
        ("abcdeSfgh", "abcdefghS"), ("Sabcdef", "Sabcdef"), ("abcdSefgh", "abScdefgh"),
        ("abcdefSgh", "abcdefghS"), ("abcdSMefg", "abScdMefg"), ("abSMcd", "abScdM"),
        ("abcdefghijklSM", "abcdefghijSklM"), ("abcdSefghijklM", "abScdefghijklM"), ("ST", "ST"),
        ("SaT", "SaT"), ("SabT", "SabT"), ("SabcT", "SabcT"), ("SabcdT", "SabcdT"),
        ("SabcdeT", "SabcdeT"), ("aST", "aST"), ("abST", "abST"), ("abcST", "abScT"),
        ("abcdST", "abScdT"), ("aSbT", "abST"), ("abScT", "abScT"), ("abScdT", "abScdT"),
        ("abScdeT", "abScdeT"), ("abScdefT", "abScdefT"), ("STM", "STM"), ("SMT", "STM"),
        ("MST", "MST"), ("SaMT", "SaMT"), ("STU", "STU"), ("STaU", "STaU"), ("SaTU", "SaTU"),
        ("SaTM", "SaTM"), ("SabTM", "SabTM"), ("aSTM", "aSTM"), ("STabcdM", "STMabcd"),
        ("STaM", "STMa"), ("MSaT", "MSaT"), ("MSabT", "MSabT"), ("L", "L"), ("aL", "La"),
        ("abcdL", "Labcd"), ("abcdeL", "abcdeL"), ("abcdefgL", "abcdefgL"),
        ("abcdefghL", "abcdefghL"), ("SL", "SL"), ("LS", "LS"), ("STL", "STL"), ("SaL", "SaL"),
        // The answers to these were written down before they were sent.
        ("abcdeM", "abcdeM"), ("abcdefM", "abcdefM"), ("abcdeMfghi", "abcdefghMi"),
        ("abcdefMgh", "abcdefghM"), ("abcdeS", "abcdeS"), ("abcdefgS", "abcdefgS"),
        ("abcdefghS", "abcdefghS"), ("abcdefghiS", "abcdefghiS"), ("abcdefghijkS", "abcdefghijSk"),
        ("SabcdefghijklM", "SabcdefghijklM"), ("MabcdS", "MabScd"), ("MabcdeS", "MabcdeS"),
        ("abcdefghijklmS", "abcdefghijklmS"), ("aSM", "aSM"), ("abcdMefghij", "Mabcdefghij"),
        ("aMbNcd", "MNabcd"), ("abMcdefSghijk", "MabcdefghSijk"), ("abMcN", "MNabc"),
        ("abScdefgh", "abScdefgh"), ("MSNabcd", "MSabcdN"), ("abcM", "Mabc"),
        ("abcdSef", "abScdef"), ("abcMdNS", "MNabScd"), ("abcdeSf", "abcdefS"),
        ("abcMdeSfgh", "MabcdefghS"), ("aMS", "MaS"), ("aMbN", "MNab"), ("abScMdef", "abScdMef"),
        ("SaMNb", "SabMN"), ("aSbc", "abSc"), ("MaNSbcd", "MNabScd"), ("abcdeSMf", "abcdefSM"),
        ("abcdeMNfg", "abcdefgMN"), ("abcMd", "Mabcd"), ("abcdefghSiMjk", "abcdefghSijkM"),
        ("abcdefghijklmnopqS", "abcdefghijklmnopqS"),
        ("abcdefghijklmnopqrS", "abcdefghijklmnopqrS"),
        ("abcdefghijklmnopqrsS", "abcdefghijklmnopqrSs"),
        ("abcdefghijklmnopqrstS", "abcdefghijklmnopqrSst"),
        ("abcdefghijklmnST", "abcdefghijklmnST"), ("abcdefghijklmnopST", "abcdefghijklmnopST"),
        ("abcdefghijklmM", "abcdefghijklmM"), ("abcdefghijklmnoM", "abcdefghijklmnoM"),
        ("abcdefghijkSM", "abcdefghijSkM"), ("abcdLefgh", "Labcdefgh"), ("abcdefLgh", "abcdefghL"),
        ("SabcdL", "SabcdL"), ("aSbcdL", "abScdL"), ("LabcdS", "LabScd"), ("STabcdUM", "STabUcdM"),
        ("STabcdeM", "STabcdeM"), ("MaSTb", "MabST"), ("MNO", "MNO"), ("SLT", "STL"),
        ("SabMNc", "SabcMN"), ("abcSLd", "abScdL"), ("SaTMbcUd", "SabcdTUM"), ("aSbTMc", "abScTM"),
        ("LM", "LM"), ("SMNT", "STMN"), ("abLcS", "LabSc"), ("aSbcdefgTMh", "abScdefTghM"),
        ("abcdMeSfTg", "MabcdefgST"), ("MNST", "MNST"), ("MSTaUbc", "MSTabUc"),
        ("MSabcNd", "MSabcdN"), ("STMN", "STMN"), ("aSbcMN", "abScMN"), ("SabcTUM", "SabcTUM"),
        ("abcdefgLh", "abcdefghL"), ("ML", "ML"), ("aSbMcdeTfg", "abScdMefTg"),
    ];
    let grid = GridSpec::default();
    for (sent, answered) in measured {
        let letters: Vec<char> = sent.chars().collect();
        let sizes = letters.iter().map(|letter| match letter {
            'S'..='U' => &GridSize::Small,
            'M'..='O' => &GridSize::Medium,
            'L' => &GridSize::Large,
            _ => &GridSize::Icon,
        });
        let order = grid.listed_order(sizes).unwrap();
        let listed: String = order.iter().map(|&index| letters[index]).collect();
        assert_eq!(listed, answered, "sent {sent}");
    }
}

#[test]
fn a_full_screen_takes_nothing_else() {
    let grid = GridSpec::default();
    let icons = vec![GridSize::Icon; 24];

    assert!(grid.fits(&icons));
    assert!(grid.fits(&[GridSize::Large, GridSize::Medium]));
    assert!(grid.fits(&[GridSize::ExtraLarge]));
    assert!(!grid.fits(icons.iter().chain([&GridSize::Icon])));
    assert!(!grid.fits(&[GridSize::Large, GridSize::Medium, GridSize::Icon]));
    assert!(!grid.fits(&[GridSize::ExtraLarge, GridSize::Icon]));
}

#[test]
fn icons_make_room_for_a_widget_when_there_are_places_enough() {
    let grid = GridSpec::default();
    let mut sizes = vec![GridSize::Icon; 20];
    sizes.push(GridSize::Small);

    // The four places that are left are a row, so two icons go to the last one.
    let cells = grid.arrange(&sizes);
    assert_eq!(cells[20], cell(2, 4, 2, 2));
    assert_eq!(cells[18..20], [cell(0, 5, 1, 1), cell(1, 5, 1, 1)]);

    for sizes in every_list(grid.page_slots(), &grid) {
        assert!(grid.fits(&sizes), "{sizes:?}");
    }
}

#[test]
fn a_widget_does_not_fit_where_it_cannot_start() {
    let grid = GridSpec {
        rows: 5,
        ..GridSpec::default()
    };

    // The last row is free and has four places, but it is alone.
    assert!(grid.fits(&[GridSize::Large, GridSize::Icon]));
    assert!(!grid.fits(&[GridSize::Large, GridSize::Small]));
}

#[test]
fn a_screen_is_listed_by_row_and_column() {
    let grid = GridSpec::default();
    let [icon, small, medium] = [GridSize::Icon, GridSize::Small, GridSize::Medium];

    // As measured on an iPhone: the app fills a gap, so it comes before the widget after it.
    let order = grid.listed_order([&small, &medium, &icon, &medium]);
    assert_eq!(order, Some(vec![0, 2, 1, 3]));
    let order = grid.listed_order([&medium, &small, &medium, &icon]);
    assert_eq!(order, Some(vec![0, 1, 3, 2]));

    // Nobody can tell what a screen looks like when something has no place on it.
    assert_eq!(
        grid.listed_order([&icon, &GridSize::Other("huge".into())]),
        None
    );
}

/// Every list of sizes that takes up to this many places.
fn every_list(places: usize, grid: &GridSpec) -> Vec<Vec<GridSize>> {
    let sizes = [
        GridSize::Icon,
        GridSize::Small,
        GridSize::Medium,
        GridSize::Large,
        GridSize::ExtraLarge,
    ];
    let mut lists = vec![Vec::new()];
    for size in &sizes {
        let slots = grid.span(size).map_or(usize::MAX, Span::slots);
        if let Some(left) = places.checked_sub(slots) {
            let mut longer = every_list(left, grid);
            for list in &mut longer {
                list.push(size.clone());
            }
            lists.append(&mut longer);
        }
    }
    lists
}

#[test]
fn listing_a_screen_by_row_and_column_moves_nothing() {
    for rows in [5, 6] {
        let grid = GridSpec {
            rows,
            ..GridSpec::default()
        };
        for sizes in every_list(grid.page_slots(), &grid) {
            let Some(order) = grid.listed_order(&sizes) else {
                continue;
            };
            let cells = grid.arrange(&sizes);
            let listed: Vec<_> = order.iter().map(|&index| cells[index]).collect();
            let arranged = grid.arrange(order.iter().map(|&index| &sizes[index]));
            assert_eq!(arranged, listed, "{sizes:?}");
        }
    }
}

#[test]
fn an_unknown_widget_size_never_counts_as_fitting() {
    let grid = GridSpec::default();

    assert_eq!(grid.span(&GridSize::Other("huge".into())), None);
    assert!(!grid.fits(&[GridSize::Other("huge".into())]));
}

#[test]
fn the_iphone_replaces_the_default_limits() {
    let metrics = Dictionary::from_iter([
        ("homeScreenIconColumns", Value::Integer(4.into())),
        ("homeScreenIconRows", Value::Integer(5.into())),
        ("homeScreenIconDockMaxCount", Value::Real(6.0)),
        ("homeScreenIconMaxPages", Value::Integer(0.into())),
        ("homeScreenIconFolderRows", Value::String("three".into())),
        ("homeScreenIconFolderMaxPages", Value::Integer((-1).into())),
    ]);

    let grid = GridSpec::from_metrics(&metrics);

    assert_eq!(grid.page_slots(), 20);
    assert_eq!(grid.dock_capacity, 6);
    assert_eq!(grid.max_pages, GridSpec::default().max_pages);
    assert_eq!(grid.folder_rows, 3);
    assert_eq!(grid.folder_max_pages, 15);
}
