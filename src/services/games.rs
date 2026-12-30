//! Game logic, kept free of Discord types so it can be tested.

use rand::{RngExt, seq::IndexedRandom};

pub const MAX_DICE: u32 = 25;
pub const MAX_SIDES: u32 = 1000;
pub const MAX_OPTIONS: usize = 20;
pub const MAX_OPTION_CHARS: usize = 100;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Coin {
    Heads,
    Tails,
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum GameError {
    #[error("Roll between 1 and {MAX_DICE} dice.")]
    DiceCount,
    #[error("Dice need between 2 and {MAX_SIDES} sides.")]
    Sides,
    #[error("Give between 2 and {MAX_OPTIONS} options, separated by commas.")]
    OptionCount,
    #[error("Each option must be at most {MAX_OPTION_CHARS} characters.")]
    OptionTooLong,
}

pub fn flip(rng: &mut impl RngExt) -> Coin {
    if rng.random_range(0..2) == 0 {
        Coin::Heads
    } else {
        Coin::Tails
    }
}

pub fn roll(rng: &mut impl RngExt, count: u32, sides: u32) -> Result<Vec<u32>, GameError> {
    if !(1..=MAX_DICE).contains(&count) {
        return Err(GameError::DiceCount);
    }
    if !(2..=MAX_SIDES).contains(&sides) {
        return Err(GameError::Sides);
    }
    Ok((0..count).map(|_| rng.random_range(1..=sides)).collect())
}

/// Splits a comma-separated list, ignoring blank entries.
pub fn parse_options(input: &str) -> Result<Vec<&str>, GameError> {
    let options: Vec<&str> = input
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();
    if !(2..=MAX_OPTIONS).contains(&options.len()) {
        return Err(GameError::OptionCount);
    }
    if options.iter().any(|o| o.chars().count() > MAX_OPTION_CHARS) {
        return Err(GameError::OptionTooLong);
    }
    Ok(options)
}

pub fn pick<'a>(rng: &mut impl RngExt, input: &'a str) -> Result<&'a str, GameError> {
    let options = parse_options(input)?;
    options.choose(rng).copied().ok_or(GameError::OptionCount)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coin_lands_on_both_sides() {
        let mut rng = rand::rng();
        let flips: Vec<Coin> = (0..200).map(|_| flip(&mut rng)).collect();
        assert!(flips.contains(&Coin::Heads) && flips.contains(&Coin::Tails));
    }

    #[test]
    fn rolls_stay_in_range() {
        let mut rng = rand::rng();
        for _ in 0..100 {
            let rolls = roll(&mut rng, MAX_DICE, 6).unwrap();
            assert_eq!(rolls.len(), MAX_DICE as usize);
            assert!(rolls.iter().all(|r| (1..=6).contains(r)));
        }
    }

    #[test]
    fn invalid_dice_are_rejected() {
        let mut rng = rand::rng();
        assert_eq!(roll(&mut rng, 0, 6), Err(GameError::DiceCount));
        assert_eq!(roll(&mut rng, MAX_DICE + 1, 6), Err(GameError::DiceCount));
        assert_eq!(roll(&mut rng, 1, 1), Err(GameError::Sides));
        assert_eq!(roll(&mut rng, 1, MAX_SIDES + 1), Err(GameError::Sides));
    }

    #[test]
    fn pick_returns_one_of_the_options() {
        let mut rng = rand::rng();
        for _ in 0..50 {
            let choice = pick(&mut rng, " a, b ,,c ").unwrap();
            assert!(["a", "b", "c"].contains(&choice));
        }
    }

    #[test]
    fn bad_option_lists_are_rejected() {
        assert_eq!(parse_options("only, ,"), Err(GameError::OptionCount));
        let many = vec!["x"; MAX_OPTIONS + 1].join(",");
        assert_eq!(parse_options(&many), Err(GameError::OptionCount));
        let long = format!("a,{}", "x".repeat(MAX_OPTION_CHARS + 1));
        assert_eq!(parse_options(&long), Err(GameError::OptionTooLong));
    }
}
