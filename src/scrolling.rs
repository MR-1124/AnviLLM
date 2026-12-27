//! Where the conversation is scrolled to.

/// Closer than this to the end counts as being there.
const NEAR: f32 = 2.0;

pub struct Scroll {
    pub at: f32,
    /// Stay at the newest line, however the text or the window grows. True until the user
    /// scrolls up, and again once they are back at the end.
    follow: bool,
}

impl Default for Scroll {
    fn default() -> Self {
        Self { at: 0.0, follow: true }
    }
}

impl Scroll {
    pub fn follow_end(&mut self) {
        self.follow = true;
    }

    /// Keep the lines on screen where they are while something unfolds below them.
    pub fn stay(&mut self) {
        self.follow = false;
    }

    /// After the text or the window changed size.
    pub fn settle(&mut self, content: f32, view: f32) {
        let end = (content - view).max(0.0);
        self.at = if self.follow { end } else { self.at.clamp(0.0, end) }.round();
    }

    /// The user scrolls.
    pub fn move_to(&mut self, to: f32, content: f32, view: f32) {
        let end = (content - view).max(0.0);
        self.at = to.clamp(0.0, end);
        self.follow = self.at >= end - NEAR;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starts_and_stays_at_the_end() {
        let mut scroll = Scroll::default();
        // The first layout comes before the window has its real size.
        scroll.settle(900.0, 0.0);
        scroll.settle(1500.0, 600.0);
        assert_eq!(scroll.at, 900.0);
        scroll.settle(1500.0, 400.0);
        assert_eq!(scroll.at, 1100.0);
    }

    #[test]
    fn leaves_the_user_alone_until_they_return() {
        let mut scroll = Scroll::default();
        scroll.settle(1500.0, 500.0);
        scroll.move_to(300.0, 1500.0, 500.0);
        scroll.settle(2000.0, 400.0);
        assert_eq!(scroll.at, 300.0);
        scroll.move_to(9999.0, 2000.0, 400.0);
        scroll.settle(2100.0, 400.0);
        assert_eq!(scroll.at, 1700.0);
    }
}
