//! The screens of the app: the home panel and one folder per tool, plus the registry that
//! lists every tool and the `Tool` trait each one implements.

mod bcrypt;
mod cidr;
mod epoch;
pub mod handoff;
mod hash;
pub mod home;
mod id_generator;
mod json_viewer;
mod jwt;
mod key_pair;
mod lorem;
pub mod markdown;
mod password;
mod qr;
mod random_string;
pub mod registry;
pub mod saved_clips;
mod text_compare;
pub mod tool;
pub mod vault;

use crate::panels::registry::ToolId;
use crate::panels::tool::Tool;
use bcrypt::BcryptTool;
use cidr::CidrCalculator;
use epoch::EpochConverter;
use hash::HashGenerator;
use id_generator::IdGenerator;
use json_viewer::JsonViewer;
use jwt::JwtDecoder;
use key_pair::KeyPairGenerator;
use lorem::LoremIpsum;
use markdown::MarkdownPreviewer;
use password::PasswordGenerator;
use qr::QrGenerator;
use random_string::RandomStringGenerator;
use saved_clips::SavedClips;
use text_compare::TextCompare;
use vault::VaultTool;

pub fn create_tool(id: ToolId) -> Box<dyn Tool> {
    match id {
        ToolId::JsonViewer => Box::new(JsonViewer::default()),
        ToolId::EpochConverter => Box::new(EpochConverter::default()),
        ToolId::JwtDecoder => Box::new(JwtDecoder::default()),
        ToolId::HashGenerator => Box::new(HashGenerator::default()),
        ToolId::IdGenerator => Box::new(IdGenerator::default()),
        ToolId::RandomString => Box::new(RandomStringGenerator::default()),
        ToolId::PasswordGenerator => Box::new(PasswordGenerator::default()),
        ToolId::Bcrypt => Box::new(BcryptTool::default()),
        ToolId::TextCompare => Box::new(TextCompare::default()),
        ToolId::MarkdownPreviewer => Box::new(MarkdownPreviewer::default()),
        ToolId::CidrCalculator => Box::new(CidrCalculator::default()),
        ToolId::QrGenerator => Box::new(QrGenerator::default()),
        ToolId::LoremIpsum => Box::new(LoremIpsum::default()),
        ToolId::KeyPair => Box::new(KeyPairGenerator::default()),
        ToolId::SavedClips => Box::new(SavedClips::default()),
        ToolId::Vault => Box::new(VaultTool::default()),
    }
}
