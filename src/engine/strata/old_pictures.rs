//! Pictures of long ago make room for the chat.

use anvillm_engine_strata::{PictureId, Turn};

/// Takes the oldest pictures out once they fill half of the context together, until they fill a
/// quarter: each time, the chat from there on is read again.
pub fn drop_old(turns: &mut [Turn], context: usize, tokens: &dyn Fn(PictureId) -> usize) {
    let mut total: usize = turns.iter().flat_map(|turn| &turn.pictures).map(|&id| tokens(id)).sum();
    if total <= context / 2 {
        return;
    }
    // The newest message keeps its pictures. If they are too much, the engine says so.
    let newest = turns.iter().rposition(|turn| !turn.pictures.is_empty()).unwrap_or(0);
    for turn in &mut turns[..newest] {
        if total <= context / 4 {
            break;
        }
        let count = turn.pictures.len();
        if count > 0 {
            total -= turn.pictures.drain(..).map(tokens).sum::<usize>();
            turn.text = format!("[{count} picture(s), too long ago to still see. Don't guess what they show.]\n\n{}", turn.text);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use anvillm_engine_strata::Role;

    #[test]
    fn old_pictures_make_room() {
        let turn = |id| Turn { pictures: vec![id], ..Turn::new(Role::User, "Look") };
        let mut turns = [turn(2), turn(3), turn(4)];
        drop_old(&mut turns, 1200, &|_| 200);
        assert_eq!(turns[0].pictures, [2]);
        drop_old(&mut turns, 1000, &|_| 200);
        assert_eq!((turns[0].pictures.len(), turns[1].pictures.len(), turns[2].pictures.len()), (0, 0, 1));
        assert_eq!(turns[0].text, "[1 picture(s), too long ago to still see. Don't guess what they show.]\n\nLook");
    }
}
