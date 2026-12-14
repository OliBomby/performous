//! Song list navigation, filtering and ordering. The host retains the song
//! objects and provides byte slices into their metadata for a single sort.
use ffi::{Key, Order, Tracks};
use std::cmp::Reverse;

#[allow(unsafe_code)]
#[cxx::bridge(namespace = "browser")]
pub mod ffi {
    #[repr(u16)]
    #[derive(Copy, Clone, PartialEq, Eq, Debug)]
    enum Order {
        Random,
        Title,
        Artist,
        Edition,
        Genre,
        Path,
        Language,
        Score,
        MostSung,
        FileTime,
        Creator,
    }
    #[derive(Copy, Clone, Default)]
    struct Tracks {
        dance: bool,
        vocals: bool,
        duet: bool,
        guitars: bool,
        drums: bool,
        keyboard: bool,
    }
    struct WebOrder {
        valid: bool,
        order: Order,
        descending: bool,
    }
    struct Key<'a> {
        index: usize,
        selected: bool,
        number: i64,
        text: &'a [u8],
    }
    extern "Rust" {
        type Browser;
        fn web_order(query: &str) -> WebOrder;
        fn new_browser(order: u16) -> Box<Browser>;
        fn order(self: &Browser) -> Order;
        fn set_order(self: &mut Browser, order: u16);
        fn change_order(self: &mut Browser, direction: i32);
        fn kind(self: &Browser) -> u16;
        fn change_kind(self: &mut Browser, direction: i32);
        fn cycle(self: &mut Browser, category: u16);
        fn accepts(self: &Browser, tracks: Tracks) -> bool;
        fn arrange(self: &mut Browser, keys: &mut [Key], descending: bool);
        fn visible(self: &Browser) -> &[usize];
        fn target(self: &Browser) -> usize;
        fn navigate(self: &mut Browser, amount: i32, relative: bool);
    }
}

const CATEGORIES: [u16; 7] = [0, 1, 2, 2, 3, 3, 4];
const ORDERS: [Order; 11] = [
    Order::Random,
    Order::Title,
    Order::Artist,
    Order::Edition,
    Order::Genre,
    Order::Path,
    Order::Language,
    Order::Score,
    Order::MostSung,
    Order::FileTime,
    Order::Creator,
];

pub struct Browser {
    order: Order,
    kind: u16,
    visible: Vec<usize>,
    target: usize,
}

pub fn new_browser(order: u16) -> Box<Browser> {
    Box::new(Browser {
        order: ORDERS.get(order as usize).copied().unwrap_or(Order::Random),
        kind: 0,
        visible: Vec::new(),
        target: 0,
    })
}

fn cycle_index(index: u16, direction: i32, size: usize) -> usize {
    if direction == 0 {
        0
    } else {
        (i64::from(index) + i64::from(direction)).rem_euclid(size as i64) as usize
    }
}

impl Browser {
    pub fn order(&self) -> Order {
        self.order
    }

    pub fn set_order(&mut self, order: u16) {
        self.order = ORDERS.get(order as usize).copied().unwrap_or(Order::Random);
    }

    pub fn change_order(&mut self, direction: i32) {
        self.order = ORDERS[cycle_index(self.order.repr, direction, ORDERS.len())];
    }

    pub fn kind(&self) -> u16 {
        self.kind
    }

    pub fn change_kind(&mut self, direction: i32) {
        self.kind = cycle_index(self.kind, direction, CATEGORIES.len()) as u16;
    }

    pub fn cycle(&mut self, category: u16) {
        let start = if CATEGORIES[self.kind as usize] == category {
            self.kind as usize + 1
        } else {
            0
        };
        self.kind = (start..CATEGORIES.len())
            .find(|&i| CATEGORIES[i] == category)
            .unwrap_or(0) as u16;
    }

    pub fn accepts(&self, tracks: Tracks) -> bool {
        let rhythm = tracks.drums || tracks.keyboard;
        match self.kind {
            1 => tracks.dance,
            2 => tracks.vocals,
            3 => tracks.duet,
            4 => tracks.guitars,
            5 => rhythm,
            6 => tracks.vocals && tracks.guitars && rhythm,
            _ => true,
        }
    }

    pub fn arrange(&mut self, keys: &mut [Key<'_>], descending: bool) {
        // The text comparators use std::string byte order. ICU is used for
        // search and XML export. Native path ordering is supplied by the host.
        match self.order {
            Order::Path => (),
            Order::Random => keys.sort_by_key(|key| key.number),
            Order::Score | Order::MostSung | Order::FileTime => {
                keys.sort_by_key(|key| Reverse(key.number))
            }
            _ => keys.sort_by_key(|key| key.text),
        }
        // Descending reverses even equal-key runs in the original browser.
        if descending {
            keys.reverse();
        }
        self.target = keys.iter().position(|key| key.selected).unwrap_or_default();
        self.visible.clear();
        self.visible.extend(keys.iter().map(|key| key.index));
    }

    pub fn visible(&self) -> &[usize] {
        &self.visible
    }
    pub fn target(&self) -> usize {
        self.target
    }

    pub fn navigate(&mut self, amount: i32, relative: bool) {
        if !self.visible.is_empty() {
            let from = if relative { self.target as i64 } else { 0 };
            self.target = (from + i64::from(amount)).rem_euclid(self.visible.len() as i64) as usize;
        }
    }
}

pub fn web_order(query: &str) -> ffi::WebOrder {
    let invalid = ffi::WebOrder {
        valid: false,
        order: Order::Random,
        descending: false,
    };
    let Some((field, direction)) = query.split_once("&order=") else {
        return invalid;
    };
    let order = match field {
        "sort=artist" => Order::Artist,
        "sort=title" => Order::Title,
        "sort=language" => Order::Language,
        "sort=edition" => Order::Edition,
        "sort=creator" => Order::Creator,
        _ => return invalid,
    };
    ffi::WebOrder {
        valid: matches!(direction, "ascending" | "descending"),
        order,
        descending: direction == "descending",
    }
}
