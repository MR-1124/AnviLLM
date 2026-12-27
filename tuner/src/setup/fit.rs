//! Which models run on this computer.

use super::card;
use super::models::Model;
use crate::computer::Computer;

/// The best one that fits, and then a smaller one for those who don't want to load that much.
pub fn suggest<'a>(models: &'a [Model], computer: &Computer) -> Result<Vec<&'a Model>, String> {
    let Some(card) = computer.card_gb else {
        return Err(match &computer.card {
            Some(card) => format!("The size of the graphics card's memory could not be read ({card}). Restart the computer and try again."),
            None => "AnviLLM needs a graphics card from NVIDIA for a model on this computer, and none was found. \
                If there is one, install its newest driver from nvidia.com and open Auto tune again."
                .to_owned(),
        });
    };
    if !card::works(computer.card_level) {
        let card = computer.card.as_deref().unwrap_or("The graphics card");
        return Err(format!("{card} can't run AnviLLM. It needs a GeForce GTX 10 or newer."));
    }
    let ram = computer.ram_gb.unwrap_or(0);
    let fits = |model: &&Model| model.fits.iter().any(|&(least_ram, least_card)| ram >= least_ram && card >= least_card);
    let found: Vec<_> = models.iter().rev().filter(fits).take(2).collect();
    if found.is_empty() {
        let (least_ram, least_card) = models[0].fits[0];
        return Err(format!(
            "The smallest model needs {least_ram} GB of RAM and a graphics card with {least_card} GB of memory. \
             This computer has {ram} GB and {card} GB, so none would run well."
        ));
    }
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::setup::models::List;

    fn on(ram: u64, card: u64) -> Vec<String> {
        let computer = Computer { card: Some("Card".into()), card_gb: Some(card), ram_gb: Some(ram), ..Computer::default() };
        let list = List::built_in();
        suggest(&list.models, &computer).map_or(Vec::new(), |found| found.iter().map(|model| model.version.clone()).collect())
    }

    #[test]
    fn suggests_the_best_one_that_fits() {
        assert_eq!(on(16, 6), ["GSQ-RCO IQ3_XXS"]);
        assert_eq!(on(16, 8), ["GSQ-RCO Q3_K", "GSQ-RCO IQ3_XXS"]);
        assert_eq!(on(16, 12)[0], "GSQ-RCO Q4_K_S");
        assert_eq!(on(16, 24)[0], "UD-Q4_K_XL");
        assert_eq!(on(32, 6)[0], "UD-Q4_K_XL");
        assert_eq!(on(32, 12)[0], "UD-Q5_K_M");
        assert_eq!(on(64, 8)[0], "UD-Q6_K_XL");
        assert!(on(8, 8).is_empty() && on(16, 4).is_empty());
    }

    #[test]
    fn says_why_nothing_fits() {
        let list = List::built_in();
        let why = |computer: Computer| suggest(&list.models, &computer).err().unwrap();
        assert!(why(Computer { ram_gb: Some(64), ..Computer::default() }).contains("NVIDIA"));
        let old = Computer { card: Some("GeForce GTX 980 Ti".into()), card_gb: Some(6), card_level: Some((5, 2)), ram_gb: Some(16), ..Computer::default() };
        assert!(why(old).starts_with("GeForce GTX 980 Ti can't run AnviLLM"));
        let small = Computer { card: Some("Card".into()), card_gb: Some(4), ram_gb: Some(8), ..Computer::default() };
        assert!(why(small).contains("8 GB and 4 GB"));
    }
}
