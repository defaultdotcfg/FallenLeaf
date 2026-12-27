//! a tab or the legend tapped: the title takes a while to turn the page, w/ nothing of it on the second screen meanwhile.
//! What was there stays on the window till the next page is

/// frames a page may take: the longest seen is 57, and a look at the screen comes some later
const PAGE: u32 = 80;
/// and the map's legend
const LEGEND: u32 = 45;

#[derive(Default)]
pub struct Hold {
    left: u32,
}

impl Hold {
    /// each frame: where the screen is tapped, if one of the menus or a map is up, and if a button that leaves went down
    pub fn step(&mut self, tap: Option<(u16, u16)>, board: bool, map: bool, leaves: bool) {
        self.left = self.left.saturating_sub(1);
        match tap {
            Some((x, y)) if board && y < 24 && x < 170 => self.left = PAGE,
            Some((x, y)) if map && x > 260 && (100..145).contains(&y) => self.left = LEGEND,
            _ => {}
        }
        if leaves {
            self.left = 0;
        }
    }

    /// a new look at the screen: true when there's `nothing` on it only because the page is being turned
    pub fn keeps(&self, nothing: bool) -> bool {
        nothing && self.left > 0
    }

    pub fn on(&self) -> bool {
        self.left > 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tab_holds_for_a_while_and_not_for_ever() {
        let mut hold = Hold::default();
        assert!(!hold.keeps(true));
        hold.step(Some((78, 10)), true, false, false);
        assert!(hold.keeps(true) && !hold.keeps(false));
        (0..PAGE).for_each(|_| hold.step(None, false, false, false));
        assert!(!hold.keeps(true));
    }

    #[test]
    fn an_item_the_chat_or_leaving_doesnt() {
        let mut hold = Hold::default();
        hold.step(Some((78, 100)), true, false, false);
        hold.step(Some((160, 228)), false, true, false);
        assert!(!hold.on());
        hold.step(Some((266, 122)), false, true, false);
        assert!(hold.on());
        hold.step(None, false, true, true);
        assert!(!hold.on());
    }
}
