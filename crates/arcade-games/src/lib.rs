#![allow(unexpected_cfgs, clashing_extern_declarations)]

pub mod asteroids;
pub mod asteroids_ref;
pub mod centipede;
pub mod centipede_ref;
pub mod common;
pub mod defender;
pub mod defender_ref;
pub mod digdug;
pub mod digdug_ref;
pub mod dingo_dash;
pub mod dingo_ref;
pub mod dk_arcade;
pub mod dkongjr_ref;
pub mod donkey_kong;
pub mod donkey_kong_jr;
pub mod frogger;
pub mod frogger_ref;
pub mod galaga;
pub mod galaga_ref;
pub mod galaxian;
pub mod galaxian_ref;
pub mod gpu_shared;
pub mod missile_command;
pub mod missile_ref;
pub mod mk_ref;
pub mod mortal_kombat;
pub mod ms_pacman;
pub mod mspacman_ref;
pub mod pacman;
pub mod pacman_ref;
pub mod qbert;
pub mod qbert_ref;
pub mod rom_assets;
pub mod sf1_ref;
pub mod sf2_ref;
pub mod simpsons;
pub mod simpsons_ref;
pub mod space_invaders;
pub mod star_wars;
pub mod starwars_ref;
pub mod street_fighter;
pub mod street_fighter_2;
pub mod tempest;
pub mod tempest_ref;
pub mod tmnt;
pub mod tmnt_ref;

use arcade_core::{ArcadeGame, GameId};

pub fn create_game(id: GameId) -> Box<dyn ArcadeGame> {
    match id {
        GameId::Asteroids => Box::new(asteroids::AsteroidsGame::new()),
        GameId::Centipede => Box::new(centipede::CentipedeGame::new()),
        GameId::Defender => Box::new(defender::DefenderGame::new()),
        GameId::DigDug => Box::new(digdug::DigDugGame::new()),
        GameId::DingoDash => Box::new(dingo_dash::DingoDashGame::new()),
        GameId::DonkeyKong => Box::new(donkey_kong::DonkeyKongGame::new()),
        GameId::DonkeyKongJr => Box::new(donkey_kong_jr::DonkeyKongJrGame::new()),
        GameId::Frogger => Box::new(frogger::FroggerGame::new()),
        GameId::Galaga => Box::new(galaga::GalagaGame::new()),
        GameId::Galaxian => Box::new(galaxian::GalaxianGame::new()),
        GameId::SpaceInvaders => Box::new(space_invaders::SpaceInvadersGame::new()),
        GameId::MissileCommand => Box::new(missile_command::MissileCommandGame::new()),
        GameId::MortalKombat => Box::new(mortal_kombat::MortalKombatGame::new()),
        GameId::MsPacMan => Box::new(ms_pacman::MsPacManGame::new()),
        GameId::PacMan => Box::new(pacman::PacManGame::new()),
        GameId::QBert => Box::new(qbert::QBertGame::new()),
        GameId::StarWars => Box::new(star_wars::StarWarsGame::new()),
        GameId::StreetFighter => Box::new(street_fighter::StreetFighterGame::new()),
        GameId::StreetFighter2 => Box::new(street_fighter_2::StreetFighter2Game::new()),
        GameId::Tempest => Box::new(tempest::TempestGame::new()),
        GameId::TheSimpsons => Box::new(simpsons::SimpsonsGame::new()),
        GameId::Tmnt => Box::new(tmnt::TmntGame::new()),
    }
}
