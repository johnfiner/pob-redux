//! Edits pinned NeverSink MIT filters by $type/$tier tags, preserving other lines.

mod manifest;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use pobredux_plugin_api::{Dir, Game, Host, Plugin, ToolError, ToolOutput, ToolSpec, Topic};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};

pub const SOURCE_COMMIT: &str = "a7d16509a938a7d9148b947eedf3ddcef2a0061a";
pub const STYLES: &[&str] = &["default", "darkmode", "vaal", "aura", "cobalt", "mythic", "zen"];
pub const COLOURS: &[&str] = &[
    "Red", "Green", "Blue", "Brown", "White", "Yellow", "Cyan", "Grey", "Orange", "Pink", "Purple",
];
pub const SHAPES: &[&str] = &[
    "Circle", "Diamond", "Hexagon", "Square", "Star", "Triangle", "Cross", "Moon", "Raindrop", "Kite", "Pentagon", "UpsideDownHouse",
];
pub const WEAPONS: &[&str] = &[
    "bows", "crossbows", "wands", "foci", "shieldsar", "shieldsarev", "shieldsares", "sceptres", "staves", "spears", "bucklers",
    "onehandmaces", "twohandmaces", "onehandswords", "twohandswords", "daggers", "traps", "talismans", "quarterstaves", "quivers",
];
pub const ENDGAME_WEAPON_CLASSES: &[&str] = &[
    "Bows", "Crossbows", "Daggers", "One Hand Maces", "One Hand Swords",
    "Quarterstaves", "Quivers", "Sceptres", "Spears", "Staves", "Talismans",
    "Traps", "Two Hand Maces", "Two Hand Swords", "Wands",
];
pub const POE2_CLASSES: &[&str] = &[
    "Amulets", "Augment", "Belts", "Body Armours", "Boots", "Bows", "Bucklers", "Charms", "Coin",
    "Crest Shields", "Crossbows", "Daggers", "Expedition Logbook", "Fishing Rods", "Foci", "Gloves",
    "Helmets", "Incubators", "Instance Local Items", "Jewels", "Life Flasks", "Mana Flasks",
    "Map Fragments", "Omen", "One Hand Maces", "One Hand Swords", "Pinnacle Keys", "Quarterstaves",
    "Quest Items", "Quivers", "Rings", "Sceptres", "Skill Gems", "Spears", "Stackable Currency",
    "Staves", "Support Gems", "Tablet", "Talismans", "Targes", "Tower Shields", "Traps",
    "Two Hand Maces", "Two Hand Swords", "Vault Keys", "Wands", "Waystones", "Wombgifts",
];
pub const RARE_RANKS: &[&str] = &["a", "b", "c", "d", "untiered", "hide"];
pub const ARMOURS: &[&str] = &["ar", "ev", "es", "arev", "ares", "eves"];
pub const CLASSES: &[&str] = &[
    "Warrior", "Ranger", "Huntress", "Mercenary", "Witch", "Sorceress", "Monk", "Druid", "Duelist", "Shadow",
];

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct BuildFit {
    pub enabled: bool,
    pub weapons: Vec<String>,
    pub armours: Vec<String>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct EndgameFit {
    pub enabled: bool,
    pub prioritize_selected: bool,
    pub highlight_weapons: bool,
    pub show_any_t4_t5: bool,
    pub show_best_other_classes: bool,
    pub hide_crafting_below_82: bool,
    pub only_best_basetypes: bool,
    pub hide_untiered_rares: bool,
    pub hide_untiered_magics: bool,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct EndgameHide {
    pub rare_weapons: Vec<String>,
    pub rare_armours: Vec<String>,
    pub crafting_weapons: Vec<String>,
    pub crafting_armours: Vec<String>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct SsfMode {
    pub enabled: bool,
    pub keep_crafting_currency: bool,
    pub keep_runes: bool,
    pub keep_salvageable: bool,
    pub keep_league_mats: bool,
    pub hide_chancing_bases: bool,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(untagged)]
pub enum Effect<T> {
    Value(T),
    None(String),
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Beam {
    pub colour: String,
    pub temporary: bool,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Icon {
    pub size: u8,
    pub colour: String,
    pub shape: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Sound {
    pub id: u8,
    pub volume: u16,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Look {
    pub text: Option<[u8; 4]>,
    pub border: Option<[u8; 4]>,
    pub background: Option<[u8; 4]>,
    pub font_size: Option<u8>,
    pub beam: Option<Effect<Beam>>,
    pub icon: Option<Effect<Icon>>,
    pub sound: Option<Effect<Sound>>,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct TierOverride {
    pub show: Option<bool>,
    #[serde(flatten)]
    pub look: Look,
}

impl<'de> Deserialize<'de> for TierOverride {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        use serde::de::Error;
        let mut value = Value::deserialize(deserializer)?;
        let fields = value.as_object_mut().ok_or_else(|| D::Error::custom("Expected a tier override object"))?;
        let show = serde_json::from_value(fields.remove("show").unwrap_or(Value::Null)).map_err(D::Error::custom)?;
        let look = serde_json::from_value(value).map_err(D::Error::custom)?;
        Ok(Self { show, look })
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Rule {
    pub name: String,
    pub action: String,
    #[serde(default)]
    pub base_types: Vec<String>,
    #[serde(default)]
    pub classes: Vec<String>,
    pub rarity: Option<String>,
    pub min_item_level: Option<u8>,
    #[serde(default)]
    pub look: Look,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    pub strictness: u8,
    pub style: String,
    pub build_fit: BuildFit,
    pub endgame_fit: EndgameFit,
    pub endgame_hide: EndgameHide,
    pub rare_bases: BTreeMap<String, String>,
    pub ssf: SsfMode,
    pub tiers: BTreeMap<String, TierOverride>,
    pub rules: Vec<Rule>,
    pub folder: Option<String>,
    pub file_name: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            strictness: 2,
            style: "default".into(),
            build_fit: BuildFit::default(),
            endgame_fit: EndgameFit::default(),
            endgame_hide: EndgameHide::default(),
            rare_bases: BTreeMap::new(),
            ssf: SsfMode::default(),
            tiers: BTreeMap::new(),
            rules: Vec::new(),
            folder: None,
            file_name: "PoB Redux.filter".into(),
        }
    }
}

fn valid_text(s: &str) -> bool {
    !s.trim().is_empty() && s.len() <= 200 && !s.chars().any(char::is_control)
}

fn valid_filter_text(s: &str) -> bool {
    valid_text(s) && !s.contains(['"', '\\'])
}

fn validate_effect<T>(effect: &Option<Effect<T>>, check: impl Fn(&T) -> bool) -> bool {
    match effect {
        None => true,
        Some(Effect::None(s)) => s == "none",
        Some(Effect::Value(v)) => check(v),
    }
}

impl Look {
    fn validate(&self) -> Result<(), String> {
        let valid_icon = |icon: &Icon| {
            icon.size <= 2 && COLOURS.contains(&icon.colour.as_str()) && SHAPES.contains(&icon.shape.as_str())
        };
        if self.font_size.is_some_and(|n| !(18..=45).contains(&n))
            || !validate_effect(&self.beam, |b| COLOURS.contains(&b.colour.as_str()))
            || !validate_effect(&self.icon, valid_icon)
            || !validate_effect(&self.sound, |s| (1..=16).contains(&s.id) && s.volume <= 300)
        {
            return Err("Invalid look: font 18–45, sound 1–16 / volume 0–300, icon size 0–2; use a listed colour and shape, or none".into());
        }
        Ok(())
    }
}

impl Settings {
    pub fn validate(&self) -> Result<(), String> {
        if self.strictness > 6 || !STYLES.contains(&self.style.as_str()) {
            return Err("Choose strictness 0–6 and a supported style".into());
        }
        if self.build_fit.weapons.iter().any(|s| !WEAPONS.contains(&s.as_str()))
            || self.build_fit.armours.iter().any(|s| !ARMOURS.contains(&s.as_str()))
        {
            return Err("Unknown build-fit type".into());
        }
        if self.endgame_hide.rare_weapons.iter().chain(&self.endgame_hide.crafting_weapons).any(|s| !ENDGAME_WEAPON_CLASSES.contains(&s.as_str()))
            || self.endgame_hide.rare_armours.iter().chain(&self.endgame_hide.crafting_armours).any(|s| !ARMOURS.contains(&s.as_str()))
        {
            return Err("Unknown endgame hide weapon class or armour type".into());
        }
        if self.rare_bases.len() > 1000 {
            return Err("Too many rare base overrides".into());
        }
        for (base, rank) in &self.rare_bases {
            if !valid_filter_text(base) || !RARE_RANKS.contains(&rank.as_str()) {
                return Err("Rare base overrides need valid BaseType names and rank a, b, c, d, untiered or hide".into());
            }
        }
        if !valid_text(&self.file_name)
            || self.file_name.contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|'])
            || !self.file_name.ends_with(".filter")
            || self.file_name.starts_with('.')
        {
            return Err("Use a file name ending in .filter without a directory".into());
        }
        if let Some(folder) = &self.folder {
            let path = Path::new(folder);
            let online = path.components().any(|c| c.as_os_str().to_string_lossy().eq_ignore_ascii_case("OnlineFilters"));
            if !path.is_absolute() || online {
                return Err("Choose an absolute local filter folder outside OnlineFilters".into());
            }
        }
        if self.tiers.len() > 2000 || self.rules.len() > 200 {
            return Err("Too many filter overrides".into());
        }
        for (key, tier) in &self.tiers {
            if !valid_text(key) || key.split('|').count() != 2 || key.split('|').any(|s| !valid_text(s)) {
                return Err("Tier keys must be type|tier from get_loot_filter".into());
            }
            tier.look.validate()?;
        }
        let mut names = BTreeSet::new();
        for rule in &self.rules {
            if !valid_filter_text(&rule.name) || rule.base_types.iter().chain(&rule.classes).any(|s| !valid_filter_text(s)) {
                return Err("Rule names, BaseType and Class must be nonempty single-line text without quotes or backslashes".into());
            }
            if !names.insert(&rule.name) || !["show", "hide", "highlight"].contains(&rule.action.as_str()) {
                return Err("Rules need unique names and action show, hide or highlight".into());
            }
            if rule.base_types.len() + rule.classes.len() > 200 {
                return Err("Too many BaseType or Class values".into());
            }
            if rule.base_types.is_empty() && rule.classes.is_empty() && rule.rarity.is_none() && rule.min_item_level.is_none() {
                return Err("Each rule needs at least one item condition".into());
            }
            if rule.rarity.as_ref().is_some_and(|s| !["Normal", "Magic", "Rare", "Unique"].contains(&s.as_str())) {
                return Err("Rarity must be Normal, Magic, Rare or Unique".into());
            }
            for cls in &rule.classes {
                if !POE2_CLASSES.contains(&cls.as_str()) {
                    let needle = cls.to_ascii_lowercase();
                    let stem = needle.trim_end_matches('s');
                    let mut hints: Vec<&str> = POE2_CLASSES
                        .iter()
                        .copied()
                        .filter(|c| {
                            let cl = c.to_ascii_lowercase();
                            cl.contains(stem) || needle.contains(cl.trim_end_matches('s'))
                        })
                        .collect();
                    if stem == "shield" && !hints.contains(&"Targes") {
                        hints.push("Targes");
                    }
                    let suggestion = if hints.is_empty() {
                        String::new()
                    } else {
                        format!(" Did you mean: {}?", hints.iter().map(|h| format!("\"{h}\"")).collect::<Vec<_>>().join(", "))
                    };
                    return Err(format!("Unknown PoE2 Class \"{cls}\".{suggestion}"));
                }
            }
            rule.look.validate()?;
        }
        Ok(())
    }
}

#[derive(Debug)]
struct Block {
    start: usize,
    end: usize,
    group: String,
    tier: String,
}

fn action(line: &str) -> Option<&str> {
    let head = line.trim_start().split('#').next()?.trim();
    ["Show", "Hide", "Minimal"].into_iter().find(|s| head == *s)
}

fn tag(line: &str, name: &str) -> String {
    line.split_once('#')
        .and_then(|(_, comment)| comment.split_whitespace().find_map(|s| s.strip_prefix(name)))
        .unwrap_or("")
        .to_string()
}

fn blocks(lines: &[&str]) -> Vec<Block> {
    let mut out: Vec<Block> = Vec::new();
    let mut active = false;
    for (i, line) in lines.iter().enumerate() {
        if action(line).is_some() {
            if active {
                out.last_mut().unwrap().end = i;
            }
            out.push(Block {
                start: i,
                end: lines.len(),
                group: tag(line, "$type->"),
                tier: tag(line, "$tier->"),
            });
            active = true;
        } else if active && line.trim_start().starts_with('#') && i > 0 && lines[i - 1].trim().is_empty() {
            out.last_mut().unwrap().end = i;
            active = false;
        }
    }
    out
}

fn directive(line: &str) -> &str {
    line.split_whitespace().next().unwrap_or("")
}

fn set_line(lines: &mut Vec<String>, names: &[&str], value: String, newline: &str) {
    let first = lines.iter().position(|l| names.contains(&directive(l)));
    let indentation = first.map(|i| {
        lines[i].chars().take_while(|c| c.is_whitespace() && *c != '\r' && *c != '\n').collect::<String>()
    }).unwrap_or_else(|| "\t".into());
    let at = first.unwrap_or_else(|| {
        lines.iter().rposition(|l| !l.trim().is_empty()).map(|i| i + 1).unwrap_or(lines.len())
    });
    lines.retain(|l| !names.contains(&directive(l)));
    let at = at.min(lines.len());
    if at > 0 && !lines[at - 1].ends_with('\n') {
        lines[at - 1].push_str(newline);
    }
    lines.insert(at, format!("{indentation}{value}{newline}"));
}

fn apply_look(lines: &mut Vec<String>, look: &Look, newline: &str) {
    let colours = [("SetTextColor", look.text), ("SetBorderColor", look.border), ("SetBackgroundColor", look.background)];
    for (name, colour) in colours {
        if let Some(c) = colour {
            set_line(lines, &[name], format!("{name} {} {} {} {}", c[0], c[1], c[2], c[3]), newline);
        }
    }
    if let Some(size) = look.font_size {
        set_line(lines, &["SetFontSize"], format!("SetFontSize {size}"), newline);
    }
    if let Some(effect) = &look.beam {
        let line = match effect {
            Effect::None(_) => "PlayEffect None".into(),
            Effect::Value(beam) => {
                let temporary = if beam.temporary {
                    " Temp"
                } else {
                    ""
                };
                format!("PlayEffect {}{temporary}", beam.colour)
            }
        };
        set_line(lines, &["PlayEffect"], line, newline);
    }
    if let Some(effect) = &look.icon {
        let line = match effect {
            Effect::None(_) => "MinimapIcon -1".into(),
            Effect::Value(icon) => format!("MinimapIcon {} {} {}", icon.size, icon.colour, icon.shape),
        };
        set_line(lines, &["MinimapIcon"], line, newline);
    }
    if let Some(effect) = &look.sound {
        let line = match effect {
            Effect::None(_) => "PlayAlertSound None".into(),
            Effect::Value(sound) => format!("PlayAlertSound {} {}", sound.id, sound.volume),
        };
        let names = ["PlayAlertSound", "PlayAlertSoundPositional", "CustomAlertSound", "CustomAlertSoundOptional"];
        set_line(lines, &names, line, newline);
    }
}

fn rule_block(rule: &Rule, newline: &str) -> String {
    let action = if rule.action == "hide" {
        "Hide"
    } else {
        "Show"
    };
    let mut lines = vec![format!("{action} # PoB Redux: {}{newline}", rule.name)];
    for (name, values) in [("BaseType", &rule.base_types), ("Class", &rule.classes)] {
        if !values.is_empty() {
            let quoted = values.iter().map(|s| format!("\"{s}\"")).collect::<Vec<_>>().join(" ");
            lines.push(format!("\t{name} == {quoted}{newline}"));
        }
    }
    if let Some(rarity) = &rule.rarity {
        lines.push(format!("\tRarity == {rarity}{newline}"));
    }
    if let Some(level) = rule.min_item_level {
        lines.push(format!("\tItemLevel >= {level}{newline}"));
    }
    if rule.action == "highlight" {
        let highlight = Look {
            font_size: Some(45),
            border: Some([255, 255, 255, 255]),
            beam: Some(Effect::Value(Beam { colour: "White".into(), temporary: false })),
            icon: Some(Effect::Value(Icon { size: 0, colour: "White".into(), shape: "Star".into() })),
            ..Look::default()
        };
        apply_look(&mut lines, &highlight, newline);
    }
    apply_look(&mut lines, &rule.look, newline);
    lines.push(newline.into());
    lines.concat()
}

fn weapon_class_for_slug(slug: &str) -> Option<&'static str> {
    Some(match slug {
        "bows" => "Bows",
        "crossbows" => "Crossbows",
        "daggers" => "Daggers",
        "onehandmaces" => "One Hand Maces",
        "onehandswords" => "One Hand Swords",
        "quarterstaves" => "Quarterstaves",
        "quivers" => "Quivers",
        "sceptres" => "Sceptres",
        "spears" => "Spears",
        "staves" => "Staves",
        "talismans" => "Talismans",
        "traps" => "Traps",
        "twohandmaces" => "Two Hand Maces",
        "twohandswords" => "Two Hand Swords",
        "wands" => "Wands",
        _ => return None,
    })
}

fn rare_block_rank(group: &str, tier: &str) -> Option<(&'static str, &'static str)> {
    match group {
        "rr" => {
            let rank = if tier.starts_with("t1_") || tier == "t1" {
                "a"
            } else if tier.starts_with("t2_") || tier == "t2" {
                "b"
            } else if tier.starts_with("t3_") || tier == "t3" {
                "c"
            } else if tier.starts_with("t4_") || tier == "t4" {
                "d"
            } else if tier.starts_with("t5_") || tier == "t5" {
                "untiered"
            } else {
                return None;
            };
            Some(("gear", rank))
        }
        "rr->jewellery" | "rr->jewelleryeg" => {
            let rank = match tier {
                "t1" => "a",
                "t2" => "b",
                "t3" => "c",
                "t4" => "d",
                _ => return None,
            };
            Some(("jewellery", rank))
        }
        "ut->rare" | "ut->magic" => {
            if tier.starts_with("gear") {
                let rank = match tier.as_bytes().last().copied()? as char {
                    'a' => "a",
                    'b' => "b",
                    'c' => "c",
                    _ => return None,
                };
                Some(("gear", rank))
            } else if tier.starts_with('j') && tier.len() >= 3 && tier.as_bytes()[1].is_ascii_digit() {
                let rank = match tier.as_bytes().last().copied()? as char {
                    'a' => "a",
                    'b' => "b",
                    'c' => "c",
                    _ => return None,
                };
                Some(("jewellery", rank))
            } else {
                None
            }
        }
        _ => None,
    }
}

fn rank_order(rank: &str) -> u8 {
    match rank {
        "a" => 0,
        "b" => 1,
        "c" => 2,
        "d" => 3,
        "untiered" => 4,
        _ => 5,
    }
}

fn quoted_values(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let code = line.split('#').next().unwrap_or("");
    let mut rest = code;
    while let Some((_, after)) = rest.split_once('"') {
        if let Some((item, tail)) = after.split_once('"') {
            out.push(item.to_string());
            rest = tail;
        } else {
            break;
        }
    }
    out
}

fn rare_base_defaults(lines: &[&str]) -> BTreeMap<String, (&'static str, &'static str)> {
    let mut map: BTreeMap<String, (&'static str, &'static str)> = BTreeMap::new();
    for block in blocks(lines) {
        let Some((kind, rank)) = rare_block_rank(&block.group, &block.tier) else {
            continue;
        };
        for line in &lines[block.start..block.end] {
            if directive(line) == "BaseType" {
                for name in quoted_values(line) {
                    map.entry(name)
                        .and_modify(|existing| {
                            if rank_order(rank) < rank_order(existing.1) {
                                *existing = (kind, rank);
                            }
                        })
                        .or_insert((kind, rank));
                }
            }
        }
    }
    map
}

fn commented_hider_blocks(lines: &[&str]) -> Vec<Block> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        let trimmed = lines[i].trim_start();
        if let Some(rest) = trimmed.strip_prefix('#') {
            if action(rest) == Some("Hide") {
                let group = tag(rest, "$type->");
                if group.starts_with("endgame->conditionalhiders->") {
                    let tier = tag(rest, "$tier->");
                    let start = i;
                    i += 1;
                    while i < lines.len() {
                        let next = lines[i].trim_start();
                        if next.starts_with('#') && !next.starts_with("#===") && !next.starts_with("# !!") && next.trim() != "#" {
                            i += 1;
                        } else {
                            break;
                        }
                    }
                    out.push(Block { start, end: i, group, tier });
                    continue;
                }
            }
        }
        i += 1;
    }
    out
}

fn effective_endgame_hides(settings: &Settings) -> (BTreeSet<String>, BTreeSet<String>, BTreeSet<String>, BTreeSet<String>) {
    let mut rare_weapons: BTreeSet<String> = settings.endgame_hide.rare_weapons.iter().cloned().collect();
    let mut rare_armours: BTreeSet<String> = settings.endgame_hide.rare_armours.iter().cloned().collect();
    let mut crafting_weapons: BTreeSet<String> = settings.endgame_hide.crafting_weapons.iter().cloned().collect();
    let mut crafting_armours: BTreeSet<String> = settings.endgame_hide.crafting_armours.iter().cloned().collect();
    if settings.endgame_fit.enabled && settings.endgame_fit.prioritize_selected {
        if !settings.build_fit.weapons.is_empty() {
            let kept: BTreeSet<&str> = settings.build_fit.weapons.iter().filter_map(|s| weapon_class_for_slug(s)).collect();
            for class in ENDGAME_WEAPON_CLASSES {
                if !kept.contains(*class) {
                    crafting_weapons.insert((*class).into());
                    if !settings.endgame_fit.show_best_other_classes {
                        rare_weapons.insert((*class).into());
                    }
                }
            }
        }
        if !settings.build_fit.armours.is_empty() {
            for armour in ARMOURS {
                if !settings.build_fit.armours.iter().any(|a| a == armour) {
                    crafting_armours.insert((*armour).into());
                    if !settings.endgame_fit.show_best_other_classes {
                        rare_armours.insert((*armour).into());
                    }
                }
            }
        }
    }
    (rare_weapons, rare_armours, crafting_weapons, crafting_armours)
}

fn non_selected_rare_hiders(settings: &Settings, newline: &str) -> String {
    if !(settings.endgame_fit.enabled && settings.endgame_fit.prioritize_selected && settings.endgame_fit.show_best_other_classes) {
        return String::new();
    }
    let mut out = String::new();
    if !settings.build_fit.weapons.is_empty() {
        let kept: BTreeSet<&str> = settings.build_fit.weapons.iter().filter_map(|s| weapon_class_for_slug(s)).collect();
        let hidden: Vec<&str> = ENDGAME_WEAPON_CLASSES.iter().copied().filter(|c| !kept.contains(c)).collect();
        if !hidden.is_empty() {
            let quoted = hidden.iter().map(|s| format!("\"{s}\"")).collect::<Vec<_>>().join(" ");
            out.push_str(&format!("Hide # PoB Redux: Endgame non-selected weapon rares{newline}"));
            out.push_str(&format!("\tSockets 0{newline}\tQuality 0{newline}\tRarity Rare{newline}"));
            if settings.endgame_fit.show_any_t4_t5 {
                out.push_str(&format!("\tUnidentifiedItemTier <= 3{newline}"));
            }
            out.push_str(&format!("\tClass == {quoted}{newline}\tAreaLevel >= 65{newline}\tSetFontSize 18{newline}{newline}"));
        }
    }
    if !settings.build_fit.armours.is_empty() {
        for (id, ar, ev, es) in [
            ("ar", "> 0", "0", "0"),
            ("ev", "0", "> 0", "0"),
            ("es", "0", "0", "> 0"),
            ("arev", "> 0", "> 0", "0"),
            ("ares", "> 0", "0", "> 0"),
            ("eves", "0", "> 0", "> 0"),
        ] {
            if !settings.build_fit.armours.iter().any(|a| a == id) {
                out.push_str(&format!("Hide # PoB Redux: Endgame non-selected {id} rares{newline}"));
                out.push_str(&format!("\tSockets 0{newline}\tQuality 0{newline}\tRarity Rare{newline}"));
                if settings.endgame_fit.show_any_t4_t5 {
                    out.push_str(&format!("\tUnidentifiedItemTier <= 3{newline}"));
                }
                out.push_str(&format!("\tBaseArmour {ar}{newline}\tBaseEvasion {ev}{newline}\tBaseEnergyShield {es}{newline}"));
                out.push_str(&format!("\tClass == \"Body Armours\" \"Boots\" \"Bucklers\" \"Crest Shields\" \"Foci\" \"Gloves\" \"Helmets\" \"Targes\" \"Tower Shields\"{newline}"));
                out.push_str(&format!("\tAreaLevel >= 65{newline}\tSetFontSize 18{newline}{newline}"));
            }
        }
    }
    out
}

fn rewrite_base_types(
    body: &mut Vec<String>,
    kind: &str,
    rank: &str,
    defaults: &BTreeMap<String, (&'static str, &'static str)>,
    rare_bases: &BTreeMap<String, String>,
    newline: &str,
) -> bool {
    let Some(idx) = body.iter().position(|l| directive(l) == "BaseType") else {
        return true;
    };
    let mut items = quoted_values(&body[idx]);
    items.retain(|name| match rare_bases.get(name) {
        Some(target) => target == rank,
        None => true,
    });
    for (name, target) in rare_bases {
        if target == rank {
            let item_kind = defaults.get(name).map(|(k, _)| *k).unwrap_or("gear");
            if item_kind == kind && !items.contains(name) {
                items.push(name.clone());
            }
        }
    }
    if items.is_empty() {
        return false;
    }
    items.sort();
    let indent: String = body[idx].chars().take_while(|c| c.is_whitespace() && *c != '\r' && *c != '\n').collect();
    let quoted = items.iter().map(|s| format!("\"{s}\"")).collect::<Vec<_>>().join(" ");
    body[idx] = format!("{indent}BaseType == {quoted}{newline}");
    true
}

pub fn apply(source: &str, settings: &Settings) -> String {
    let lines: Vec<&str> = source.split_inclusive('\n').collect();
    let newline = if source.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let mut changes = BTreeMap::new();
    let (rare_weapons, rare_armours, crafting_weapons, crafting_armours) = effective_endgame_hides(settings);
    let hide_t5_in_hiders = settings.endgame_fit.enabled && !settings.endgame_fit.show_any_t4_t5;
    if !rare_weapons.is_empty() || !rare_armours.is_empty() || !crafting_weapons.is_empty() || !crafting_armours.is_empty() {
        for block in commented_hider_blocks(&lines) {
            let is_rare = block.group == "endgame->conditionalhiders->rare";
            let is_crafting = block.group == "endgame->conditionalhiders->crafting";
            if !is_rare && !is_crafting {
                continue;
            }
            let (weapons, armours) = if is_rare {
                (&rare_weapons, &rare_armours)
            } else {
                (&crafting_weapons, &crafting_armours)
            };
            let active = if block.tier == "hideweaponsbytype" {
                !weapons.is_empty()
            } else if let Some(armour) = block.tier.strip_suffix("hider") {
                armours.contains(armour)
            } else {
                false
            };
            if !active {
                continue;
            }
            let mut body: Vec<String> = lines[block.start..block.end]
                .iter()
                .map(|l| l.trim_start().strip_prefix('#').unwrap_or(l).to_string())
                .collect();
            if block.tier == "hideweaponsbytype" {
                let quoted = weapons.iter().map(|s| format!("\"{s}\"")).collect::<Vec<_>>().join(" ");
                set_line(&mut body, &["Class"], format!("Class == {quoted}"), newline);
            }
            if hide_t5_in_hiders {
                body.retain(|l| directive(l) != "UnidentifiedItemTier");
            }
            changes.insert(block.start, (block.end, body.concat()));
        }
    }
    let defaults = if settings.rare_bases.is_empty() {
        BTreeMap::new()
    } else {
        rare_base_defaults(&lines)
    };
    let mut first_rr_t2: Option<usize> = None;
    for block in blocks(&lines) {
        if first_rr_t2.is_none() && block.group == "rr" && block.tier.starts_with("t2") {
            first_rr_t2 = Some(block.start);
        }
        let mut body: Vec<String> = lines[block.start..block.end].iter().map(|s| s.to_string()).collect();
        let mut shown = None;
        if settings.build_fit.enabled {
            let weapon_group = ["leveling->rare->weapons", "leveling->normalmagic->weapons"].contains(&block.group.as_str());
            let armour_group = ["leveling->rare->armours", "leveling->normalmagic->armours"].contains(&block.group.as_str());
            let selected = if weapon_group && WEAPONS.contains(&block.tier.as_str()) {
                Some(settings.build_fit.weapons.contains(&block.tier))
            } else if armour_group && ARMOURS.contains(&block.tier.as_str()) {
                Some(settings.build_fit.armours.contains(&block.tier))
            } else {
                None
            };
            match selected {
                Some(true) => {
                    let size = read_look(&body.iter().map(String::as_str).collect::<Vec<_>>()).font_size.unwrap_or(32);
                    let look = Look { font_size: Some((size + 4).min(45)), ..Look::default() };
                    apply_look(&mut body, &look, newline);
                }
                Some(false) => shown = Some(false),
                None => {}
            }
        }
        if settings.endgame_fit.enabled {
            let ef = &settings.endgame_fit;
            if !ef.show_any_t4_t5
                && matches!(block.group.as_str(), "ut->rare" | "ut->magic")
                && matches!(block.tier.as_str(), "anyremaining4gear" | "anyremaining5gear")
            {
                shown = Some(false);
            }
            if ef.hide_crafting_below_82
                && block.group == "endgame->normalcraft->any"
                && !block.tier.contains("ideallevel")
            {
                shown = Some(false);
            }
            if ef.only_best_basetypes {
                let drop_tier = match rare_block_rank(&block.group, &block.tier) {
                    Some(("gear", rank)) if rank != "a" => true,
                    _ => block.group == "endgame->normalcraft->any" && (block.tier.starts_with("t2") || block.tier.starts_with("t3")),
                };
                if drop_tier {
                    shown = Some(false);
                }
            }
            if ef.hide_untiered_rares && block.group == "rr" {
                shown = Some(false);
            }
            if ef.hide_untiered_magics
                && (block.group == "endgame->normalcraft->any" || block.group == "endgame->normalcraft->extra")
            {
                shown = Some(false);
            }
        }
        if settings.ssf.enabled {
            let ssf = &settings.ssf;
            let keep = (ssf.keep_crafting_currency
                && block.group == "currency"
                && matches!(block.tier.as_str(), "d" | "e" | "supplymagic"))
                || (ssf.keep_runes && block.group == "sockets->general" && block.tier == "supplylow")
                || (ssf.keep_salvageable && matches!(block.group.as_str(), "endgame->salvagable" | "rare->salvagable"))
                || (ssf.keep_league_mats
                    && matches!(
                        block.group.as_str(),
                        "currency->essence" | "currency->catalysts" | "currency->emotions" | "currency->omen"
                    )
                    && block.tier != "exhide");
            if keep {
                shown = Some(true);
            }
            if ssf.hide_chancing_bases && (block.group == "chancing" || block.group.starts_with("chancing->")) {
                shown = Some(false);
            }
        }
        if !settings.rare_bases.is_empty() {
            if let Some((kind, rank)) = rare_block_rank(&block.group, &block.tier) {
                if !rewrite_base_types(&mut body, kind, rank, &defaults, &settings.rare_bases, newline) {
                    shown = Some(false);
                }
            }
        }
        if let Some(tier) = settings.tiers.get(&format!("{}|{}", block.group, block.tier)) {
            if tier.show.is_some() {
                shown = tier.show;
            }
            apply_look(&mut body, &tier.look, newline);
        }
        if let Some(shown) = shown {
            let old = action(&body[0]).unwrap();
            let action = if shown {
                "Show"
            } else {
                "Hide"
            };
            body[0] = body[0].replacen(old, action, 1);
        }
        changes.insert(block.start, (block.end, body.concat()));
    }
    let insert = lines.iter().position(|line| line.contains("OVERRIDE AREA")).map(|i| {
        if lines.get(i + 1).is_some_and(|line| line.starts_with("#====")) {
            i + 2
        } else {
            i + 1
        }
    }).unwrap_or(0);
    let mut custom = settings.rules.iter().map(|r| rule_block(r, newline)).collect::<String>();
    if settings.endgame_fit.enabled && settings.endgame_fit.highlight_weapons && !settings.build_fit.weapons.is_empty() {
        let kept: Vec<&str> = settings.build_fit.weapons.iter().filter_map(|s| weapon_class_for_slug(s)).collect();
        if !kept.is_empty() {
            let quoted = kept.iter().map(|s| format!("\"{s}\"")).collect::<Vec<_>>().join(" ");
            custom.push_str(&format!(
                "Show # PoB Redux: Highlight build weapons{newline}\tRarity Rare{newline}\tAreaLevel >= 65{newline}\tClass == {quoted}{newline}\tSetFontSize 42{newline}\tContinue{newline}{newline}"
            ));
        }
    }
    let delayed_hiders = non_selected_rare_hiders(settings, newline);
    let mut out = String::new();
    let mut i = 0;
    while i < lines.len() {
        if i == insert && !custom.is_empty() {
            out.push_str(newline);
            out.push_str(&custom);
        }
        if Some(i) == first_rr_t2 && !delayed_hiders.is_empty() {
            out.push_str(&delayed_hiders);
        }
        if let Some((end, text)) = changes.get(&i) {
            out.push_str(text);
            i = *end;
        } else {
            out.push_str(lines[i]);
            i += 1;
        }
    }
    if lines.is_empty() {
        out.push_str(&custom);
    }
    out
}

fn read_look(lines: &[&str]) -> Look {
    let mut look = Look::default();
    for line in lines {
        let parts: Vec<&str> = line.split('#').next().unwrap_or("").split_whitespace().collect();
        let colour = || -> Option<[u8; 4]> {
            Some([
                parts.get(1)?.parse().ok()?,
                parts.get(2)?.parse().ok()?,
                parts.get(3)?.parse().ok()?,
                parts.get(4).and_then(|s| s.parse().ok()).unwrap_or(255),
            ])
        };
        match parts.first().copied().unwrap_or("") {
            "SetTextColor" => look.text = colour(),
            "SetBorderColor" => look.border = colour(),
            "SetBackgroundColor" => look.background = colour(),
            "SetFontSize" => look.font_size = parts.get(1).and_then(|s| s.parse().ok()),
            "PlayEffect" if parts.len() >= 2 => {
                look.beam = Some(match parts[1] {
                    "None" => Effect::None("none".into()),
                    colour => Effect::Value(Beam { colour: colour.into(), temporary: parts.get(2) == Some(&"Temp") }),
                });
            }
            "MinimapIcon" if parts.len() >= 2 => {
                look.icon = if parts[1] == "-1" {
                    Some(Effect::None("none".into()))
                } else if parts.len() >= 4 {
                    Some(Effect::Value(Icon {
                        size: parts[1].parse().unwrap_or(0),
                        colour: parts[2].into(),
                        shape: parts[3].into(),
                    }))
                } else {
                    None
                };
            }
            "PlayAlertSound" | "PlayAlertSoundPositional" if parts.len() >= 2 => {
                look.sound = Some(match parts[1] {
                    "None" => Effect::None("none".into()),
                    id => Effect::Value(Sound {
                        id: id.parse().unwrap_or(1),
                        volume: parts.get(2).and_then(|s| s.parse().ok()).unwrap_or(50),
                    }),
                });
            }
            _ => {}
        }
    }
    look
}

pub fn tidy(tag: &str) -> String {
    match tag {
        "s" | "a" | "b" | "c" | "d" | "e" => tag.to_uppercase(),
        "supplymagic" => "Magic supplies".into(),
        "supplieslow" => "Scrolls and shards".into(),
        "ar" => "Armour".into(),
        "ev" => "Evasion".into(),
        "es" => "Energy shield".into(),
        "arev" => "Armour / Evasion".into(),
        "ares" => "Armour / Energy shield".into(),
        "eves" => "Evasion / Energy shield".into(),
        _ => tag.replace("->", " / ").replace(['_', '-'], " "),
    }
}

fn section_id(group: &str) -> &'static str {
    if group.starts_with("fragments") || group.starts_with("relics") || group.starts_with("splinter")
        || group == "currency->splinter" || group.starts_with("currency->splinter->")
    {
        "fragments"
    } else if group == "currency" || group.starts_with("currency->")
        || group == "specialcurrency" || group.starts_with("specialcurrency->")
    {
        "currency"
    } else if group.starts_with("unique") {
        "uniques"
    } else if group.starts_with("waystone") || group.starts_with("maplike") || group.starts_with("miscmapitems") {
        "waystones"
    } else if group == "gems" || group.starts_with("gems->") {
        "gems"
    } else if group == "sockets" || group.starts_with("sockets->") {
        "socketables"
    } else if group.starts_with("jewels") {
        "jewels"
    } else if ["endgame->flasks", "endgame->charms", "leveling->flasks", "leveling->charms"]
        .iter().any(|family| group == *family || group.starts_with(&format!("{family}->")))
    {
        "flasks"
    } else if group == "gold" {
        "gold"
    } else if group == "rr"
        || group.starts_with("rr->")
        || matches!(group, "ut->rare" | "ut->magic" | "endgame->salvagable" | "rare->salvagable")
        || group.starts_with("endgame->normalcraft")
        || group.starts_with("endgame->conditionalhiders")
    {
        "endgame_rares"
    } else if group == "leveling" || group.starts_with("leveling->") {
        "campaign"
    } else {
        "other"
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct RareBaseEntry {
    pub name: String,
    pub kind: &'static str,
    pub default_rank: &'static str,
    pub rank: String,
    pub changed: bool,
}

pub fn rare_catalog(source: &str, settings: &Settings) -> Vec<RareBaseEntry> {
    let lines: Vec<&str> = source.split_inclusive('\n').collect();
    let defaults = rare_base_defaults(&lines);
    let mut entries = Vec::with_capacity(defaults.len());
    for (name, (kind, default_rank)) in &defaults {
        let rank = settings.rare_bases.get(name).cloned().unwrap_or_else(|| (*default_rank).into());
        let changed = rank != *default_rank;
        entries.push(RareBaseEntry {
            name: name.clone(),
            kind,
            default_rank,
            rank,
            changed,
        });
    }
    for (name, rank) in &settings.rare_bases {
        if !defaults.contains_key(name) {
            entries.push(RareBaseEntry {
                name: name.clone(),
                kind: "gear",
                default_rank: "untiered",
                rank: rank.clone(),
                changed: true,
            });
        }
    }
    entries.sort_by(|a, b| a.name.cmp(&b.name));
    entries
}

#[derive(Clone, Debug, Serialize)]
pub struct ChangeEntry {
    pub id: String,
    pub category: &'static str,
    pub label: String,
    pub detail: String,
    pub reset_patch: Value,
}

fn rank_label(rank: &str) -> &'static str {
    match rank {
        "a" => "Rank A",
        "b" => "Rank B",
        "c" => "Rank C",
        "d" => "Rank D",
        "untiered" => "Untiered",
        "hide" => "Hidden",
        _ => "Custom",
    }
}

pub fn summarize_changes(source: &str, settings: &Settings) -> Vec<ChangeEntry> {
    let mut out = Vec::new();
    let default = Settings::default();
    if settings.strictness != default.strictness {
        let names = ["Soft", "Regular", "Semi-strict", "Strict", "Very strict", "Uber strict", "Uber+ strict"];
        let name = names.get(settings.strictness as usize).copied().unwrap_or("Custom");
        out.push(ChangeEntry {
            id: "strictness".into(),
            category: "preset",
            label: "Strictness".into(),
            detail: format!("{name} (default: Semi-strict)"),
            reset_patch: json!({ "strictness": default.strictness }),
        });
    }
    if settings.style != default.style {
        out.push(ChangeEntry {
            id: "style".into(),
            category: "preset",
            label: "Style".into(),
            detail: format!("{} (default: default)", settings.style),
            reset_patch: json!({ "style": default.style }),
        });
    }
    if settings.build_fit.enabled {
        let weapons = if settings.build_fit.weapons.is_empty() { "none".into() } else { settings.build_fit.weapons.join(", ") };
        let armours = if settings.build_fit.armours.is_empty() { "none".into() } else { settings.build_fit.armours.join(", ") };
        out.push(ChangeEntry {
            id: "build_fit".into(),
            category: "preset",
            label: "Campaign build fit".into(),
            detail: format!("Weapons: {weapons} · Armours: {armours}"),
            reset_patch: json!({ "build_fit": { "enabled": false } }),
        });
    }
    if settings.endgame_fit.enabled {
        let ef = &settings.endgame_fit;
        let mut flags = Vec::new();
        if ef.prioritize_selected { flags.push("Prioritize selected classes"); }
        if ef.highlight_weapons { flags.push("Highlight build weapons"); }
        if !ef.show_any_t4_t5 { flags.push("Hide non-selected T4/T5"); }
        if ef.show_best_other_classes { flags.push("Keep Rank A of other classes"); }
        if ef.hide_crafting_below_82 { flags.push("Hide crafting < ilvl 82"); }
        if ef.only_best_basetypes { flags.push("Only Rank A bases"); }
        if ef.hide_untiered_rares { flags.push("Hide untiered rares"); }
        if ef.hide_untiered_magics { flags.push("Hide untiered magics"); }
        out.push(ChangeEntry {
            id: "endgame_fit".into(),
            category: "preset",
            label: "Endgame build presets".into(),
            detail: if flags.is_empty() { "Enabled (no toggles active)".into() } else { flags.join(" · ") },
            reset_patch: json!({ "endgame_fit": EndgameFit::default() }),
        });
    }
    if settings.ssf.enabled {
        let ssf = &settings.ssf;
        let mut parts = Vec::new();
        if ssf.keep_crafting_currency { parts.push("Keep crafting currency"); }
        if ssf.keep_runes { parts.push("Keep runes"); }
        if ssf.keep_salvageable { parts.push("Keep salvageables"); }
        if ssf.keep_league_mats { parts.push("Keep league crafting mats"); }
        if ssf.hide_chancing_bases { parts.push("Hide chancing bases"); }
        out.push(ChangeEntry {
            id: "ssf".into(),
            category: "preset",
            label: "SSF Mode".into(),
            detail: if parts.is_empty() { "Enabled".into() } else { parts.join(" · ") },
            reset_patch: json!({ "ssf": SsfMode::default() }),
        });
    }
    for (id, label, list, field) in [
        ("endgame_hide_rare_weapons", "Hidden Endgame Rare weapons", &settings.endgame_hide.rare_weapons, "rare_weapons"),
        ("endgame_hide_rare_armours", "Hidden Endgame Rare armours", &settings.endgame_hide.rare_armours, "rare_armours"),
        ("endgame_hide_crafting_weapons", "Hidden Endgame Crafting weapons", &settings.endgame_hide.crafting_weapons, "crafting_weapons"),
        ("endgame_hide_crafting_armours", "Hidden Endgame Crafting armours", &settings.endgame_hide.crafting_armours, "crafting_armours"),
    ] {
        if !list.is_empty() {
            out.push(ChangeEntry {
                id: id.into(),
                category: "endgame_hide",
                label: label.into(),
                detail: list.join(", "),
                reset_patch: json!({ "endgame_hide": { field: [] } }),
            });
        }
    }
    if !settings.rare_bases.is_empty() {
        let lines: Vec<&str> = source.split_inclusive('\n').collect();
        let defaults = rare_base_defaults(&lines);
        for (base, rank) in &settings.rare_bases {
            let from = defaults.get(base).map(|(_, r)| rank_label(r)).unwrap_or("Default");
            out.push(ChangeEntry {
                id: format!("rare_base:{base}"),
                category: "rare_base",
                label: base.clone(),
                detail: format!("{from} → {}", rank_label(rank)),
                reset_patch: json!({ "rare_bases": { base: null } }),
            });
        }
    }
    for (key, ov) in &settings.tiers {
        let mut parts = Vec::new();
        if let Some(show) = ov.show {
            parts.push(if show { "Show".into() } else { "Hide".into() });
        }
        if let Some(size) = ov.look.font_size {
            parts.push(format!("Font {size}"));
        }
        if ov.look.text.is_some() || ov.look.border.is_some() || ov.look.background.is_some() {
            parts.push("Custom colours".into());
        }
        if ov.look.sound.is_some() {
            parts.push("Custom sound".into());
        }
        if ov.look.beam.is_some() {
            parts.push("Custom beam".into());
        }
        if ov.look.icon.is_some() {
            parts.push("Custom icon".into());
        }
        if !parts.is_empty() {
            let (group, tier) = key.split_once('|').unwrap_or((key, ""));
            out.push(ChangeEntry {
                id: format!("tier:{key}"),
                category: "tier",
                label: format!("{} · {}", tidy(group), tidy(tier)),
                detail: parts.join(", "),
                reset_patch: json!({ "tiers": { key: null } }),
            });
        }
    }
    for rule in &settings.rules {
        let mut conds = Vec::new();
        if let Some(r) = &rule.rarity { conds.push(r.clone()); }
        if !rule.classes.is_empty() { conds.push(format!("Class: {}", rule.classes.join(", "))); }
        if !rule.base_types.is_empty() { conds.push(format!("Base: {}", rule.base_types.join(", "))); }
        if let Some(ilvl) = rule.min_item_level { conds.push(format!("ilvl >= {ilvl}")); }
        out.push(ChangeEntry {
            id: format!("rule:{}", rule.name),
            category: "rule",
            label: format!("Rule: {}", rule.name),
            detail: format!("{} ({})", rule.action, conds.join(" · ")),
            reset_patch: json!({ "rules": { "remove": [&rule.name] } }),
        });
    }
    out
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct ParsedItem {
    pub class: String,
    pub rarity: String,
    pub base_type: String,
    pub item_level: u8,
    pub area_level: u8,
    pub quality: u8,
    pub sockets: u8,
    pub unidentified_tier: u8,
    pub base_armour: u32,
    pub base_evasion: u32,
    pub base_energy_shield: u32,
    pub stack_size: u32,
    pub waystone_tier: u8,
    pub gem_level: u8,
    pub identified: bool,
    pub corrupted: bool,
    pub twice_corrupted: bool,
    pub mirrored: bool,
    pub enchanted: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct TestResult {
    pub matched: bool,
    pub action: String,
    pub rule_name: Option<String>,
    pub group: String,
    pub tier: String,
    pub section: &'static str,
    pub conditions: Vec<String>,
    pub look: Look,
    pub parsed: ParsedItem,
}

fn parse_first_u32(s: &str) -> Option<u32> {
    let digits: String = s.chars().skip_while(|c| !c.is_ascii_digit()).take_while(|c| c.is_ascii_digit()).collect();
    digits.parse().ok()
}

pub fn parse_item_text(text: &str, area_level_override: Option<u8>) -> ParsedItem {
    let mut item = ParsedItem {
        identified: true,
        stack_size: 1,
        ..ParsedItem::default()
    };
    let mut header_lines: Vec<&str> = Vec::new();
    let mut past_first_sep = false;
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() {
            continue;
        }
        if line.starts_with("--------") {
            past_first_sep = true;
            continue;
        }
        if let Some(v) = line.strip_prefix("Item Class:") {
            item.class = v.trim().to_string();
        } else if let Some(v) = line.strip_prefix("Rarity:") {
            item.rarity = v.trim().to_string();
        } else if !past_first_sep {
            header_lines.push(line);
        } else if let Some(v) = line.strip_prefix("Item Level:") {
            item.item_level = parse_first_u32(v).unwrap_or(0).min(255) as u8;
        } else if let Some(v) = line.strip_prefix("Quality:") {
            item.quality = parse_first_u32(v).unwrap_or(0).min(255) as u8;
        } else if let Some(v) = line.strip_prefix("Sockets:") {
            item.sockets = v.split_whitespace().count().min(255) as u8;
        } else if let Some(v) = line.strip_prefix("Unidentified Tier:").or_else(|| line.strip_prefix("Tier:")) {
            item.unidentified_tier = parse_first_u32(v).unwrap_or(0).min(255) as u8;
        } else if let Some(v) = line.strip_prefix("Stack Size:") {
            item.stack_size = parse_first_u32(v).unwrap_or(1);
        } else if let Some(v) = line.strip_prefix("Waystone Tier:") {
            item.waystone_tier = parse_first_u32(v).unwrap_or(0).min(255) as u8;
        } else if let Some(v) = line.strip_prefix("Level:") {
            item.gem_level = parse_first_u32(v).unwrap_or(0).min(255) as u8;
        } else if let Some(v) = line.strip_prefix("Armour:") {
            item.base_armour = parse_first_u32(v).unwrap_or(0);
        } else if let Some(v) = line.strip_prefix("Evasion Rating:") {
            item.base_evasion = parse_first_u32(v).unwrap_or(0);
        } else if let Some(v) = line.strip_prefix("Energy Shield:") {
            item.base_energy_shield = parse_first_u32(v).unwrap_or(0);
        } else if line == "Unidentified" {
            item.identified = false;
        } else if line == "Corrupted" {
            item.corrupted = true;
        } else if line == "Twice Corrupted" {
            item.twice_corrupted = true;
            item.corrupted = true;
        } else if line == "Mirrored" {
            item.mirrored = true;
        } else if line.contains("(enchant)") {
            item.enchanted = true;
        }
    }
    if let Some(last) = header_lines.last() {
        item.base_type = (*last).to_string();
    }
    if item.rarity.is_empty() {
        item.rarity = "Normal".into();
    }
    item.area_level = area_level_override.unwrap_or(if item.item_level >= 65 { item.item_level } else { item.item_level.max(1) });
    item
}

fn rarity_rank(rarity: &str) -> Option<u8> {
    match rarity {
        "Normal" => Some(0),
        "Magic" => Some(1),
        "Rare" => Some(2),
        "Unique" => Some(3),
        _ => None,
    }
}

fn eval_cmp_u32(val: u32, tokens: &[&str]) -> bool {
    match tokens {
        ["==", n] | ["=", n] | [n] => n.parse::<u32>().is_ok_and(|x| val == x),
        ["!=", n] => n.parse::<u32>().is_ok_and(|x| val != x),
        [">=", n] => n.parse::<u32>().is_ok_and(|x| val >= x),
        ["<=", n] => n.parse::<u32>().is_ok_and(|x| val <= x),
        [">", n] => n.parse::<u32>().is_ok_and(|x| val > x),
        ["<", n] => n.parse::<u32>().is_ok_and(|x| val < x),
        _ => false,
    }
}

fn eval_rarity(item_rarity: &str, tokens: &[&str]) -> bool {
    let Some(val) = rarity_rank(item_rarity) else {
        return false;
    };
    if tokens.len() >= 2 && matches!(tokens[0], "==" | "=" | "!=" | ">=" | "<=" | ">" | "<") {
        let Some(target) = rarity_rank(tokens[1]) else {
            return false;
        };
        return match tokens[0] {
            "==" | "=" => val == target,
            "!=" => val != target,
            ">=" => val >= target,
            "<=" => val <= target,
            ">" => val > target,
            "<" => val < target,
            _ => false,
        };
    }
    tokens.iter().any(|t| *t == item_rarity)
}

fn eval_string_list(item_val: &str, line: &str, allow_magic_affix_match: bool) -> bool {
    if item_val.is_empty() {
        return false;
    }
    let code = line.split('#').next().unwrap_or("");
    let exact = code.contains("==");
    let vals = quoted_values(code);
    if vals.is_empty() {
        let rest: Vec<&str> = code.split_whitespace().skip(1).filter(|t| *t != "==" && *t != "=").collect();
        return rest.iter().any(|v| if exact { item_val == *v } else { item_val.contains(v) });
    }
    vals.iter().any(|v| {
        if exact && !allow_magic_affix_match {
            item_val == v
        } else {
            item_val == v || item_val.contains(v.as_str())
        }
    })
}

fn eval_bool(actual: bool, args: &[&str]) -> bool {
    args.first().is_some_and(|v| (*v == "True") == actual)
}

fn is_display_directive(dir: &str) -> bool {
    dir.starts_with("Set")
        || dir.starts_with("Play")
        || dir.starts_with("CustomAlertSound")
        || matches!(dir, "MinimapIcon" | "DisableDropSound" | "EnableDropSound" | "AlwaysShow" | "Continue")
}

fn summarize_condition_line(line: &str, parsed: &ParsedItem) -> Option<String> {
    let code = line.split('#').next().unwrap_or("").trim();
    if code.is_empty() {
        return None;
    }
    let dir = code.split_whitespace().next().unwrap_or("");
    if is_display_directive(dir) {
        return None;
    }
    if matches!(dir, "BaseType" | "Class") {
        let vals = quoted_values(code);
        if vals.len() > 3 {
            let target = if dir == "BaseType" { &parsed.base_type } else { &parsed.class };
            let matched = vals.iter().find(|v| target == *v || target.contains(v.as_str())).map(String::as_str).unwrap_or(&vals[0]);
            return Some(format!("{dir} == \"{matched}\" (+{} others)", vals.len() - 1));
        }
    }
    Some(code.to_string())
}

fn merge_look(base: &mut Look, overlay: &Look) {
    if overlay.text.is_some() { base.text = overlay.text; }
    if overlay.border.is_some() { base.border = overlay.border; }
    if overlay.background.is_some() { base.background = overlay.background; }
    if overlay.font_size.is_some() { base.font_size = overlay.font_size; }
    if overlay.beam.is_some() { base.beam = overlay.beam.clone(); }
    if overlay.icon.is_some() { base.icon = overlay.icon.clone(); }
    if overlay.sound.is_some() { base.sound = overlay.sound.clone(); }
}

pub fn test_item(effective: &str, item_text: &str, area_level: Option<u8>) -> TestResult {
    let parsed = parse_item_text(item_text, area_level);
    let magic_id = parsed.identified && parsed.rarity == "Magic";
    let lines: Vec<&str> = effective.split_inclusive('\n').collect();
    let mut accumulated_look = Look::default();
    for block in blocks(&lines) {
        let slice = &lines[block.start..block.end];
        let mut matches = true;
        let mut is_continue = false;
        for line in &slice[1..] {
            let code = line.split('#').next().unwrap_or("").trim();
            if code.is_empty() {
                continue;
            }
            let tokens: Vec<&str> = code.split_whitespace().collect();
            let dir = tokens[0];
            let args = &tokens[1..];
            let ok = match dir {
                "Continue" => { is_continue = true; true }
                d if is_display_directive(d) => true,
                "Class" => eval_string_list(&parsed.class, code, false),
                "BaseType" => eval_string_list(&parsed.base_type, code, magic_id),
                "Rarity" => eval_rarity(&parsed.rarity, args),
                "ItemLevel" => eval_cmp_u32(parsed.item_level as u32, args),
                "AreaLevel" => eval_cmp_u32(parsed.area_level as u32, args),
                "Quality" => eval_cmp_u32(parsed.quality as u32, args),
                "Sockets" => eval_cmp_u32(parsed.sockets as u32, args),
                "UnidentifiedItemTier" => eval_cmp_u32(parsed.unidentified_tier as u32, args),
                "BaseArmour" => eval_cmp_u32(parsed.base_armour, args),
                "BaseEvasion" => eval_cmp_u32(parsed.base_evasion, args),
                "BaseEnergyShield" => eval_cmp_u32(parsed.base_energy_shield, args),
                "StackSize" => eval_cmp_u32(parsed.stack_size, args),
                "WaystoneTier" => eval_cmp_u32(parsed.waystone_tier as u32, args),
                "GemLevel" => eval_cmp_u32(parsed.gem_level as u32, args),
                "Identified" => eval_bool(parsed.identified, args),
                "Corrupted" => eval_bool(parsed.corrupted, args),
                "TwiceCorrupted" => eval_bool(parsed.twice_corrupted, args),
                "Mirrored" => eval_bool(parsed.mirrored, args),
                "AnyEnchantment" => eval_bool(parsed.enchanted, args),
                _ => false,
            };
            if !ok {
                matches = false;
                break;
            }
        }
        if !matches {
            continue;
        }
        let block_look = read_look(slice);
        merge_look(&mut accumulated_look, &block_look);
        if is_continue {
            continue;
        }
        let act = action(slice[0]).unwrap_or("Show").to_string();
        let rule_name = slice[0].split_once("# PoB Redux:").map(|(_, name)| name.trim().to_string());
        let section = if block.group.is_empty() { "other" } else { section_id(&block.group) };
        let conditions = slice[1..].iter().filter_map(|l| summarize_condition_line(l, &parsed)).collect();
        return TestResult {
            matched: true,
            action: act,
            rule_name,
            group: block.group,
            tier: block.tier,
            section,
            conditions,
            look: accumulated_look,
            parsed,
        };
    }
    TestResult {
        matched: false,
        action: "Show".into(),
        rule_name: None,
        group: String::new(),
        tier: String::new(),
        section: "other",
        conditions: Vec::new(),
        look: accumulated_look,
        parsed,
    }
}

#[derive(Serialize)]
pub struct Tier {
    pub section: &'static str,
    pub r#type: String,
    pub tier: String,
    pub label: String,
    pub shown: bool,
    pub look: Look,
    pub item_count: usize,
    pub base_types: Vec<String>,
}

pub fn groups(source: &str) -> Vec<Tier> {
    let lines: Vec<&str> = source.split_inclusive('\n').collect();
    let mut tiers: BTreeMap<String, Tier> = BTreeMap::new();
    let quoted = regex::Regex::new(r#""([^"\r\n]*)""#).unwrap();
    for block in blocks(&lines) {
        if block.group.is_empty() || block.tier.is_empty() {
            continue;
        }
        let entry = tiers.entry(format!("{}|{}", block.group, block.tier)).or_insert_with(|| Tier {
            section: section_id(&block.group),
            label: tidy(&block.tier),
            r#type: block.group.clone(),
            tier: block.tier.clone(),
            shown: action(lines[block.start]) != Some("Hide"),
            look: read_look(&lines[block.start..block.end]),
            item_count: 0,
            base_types: Vec::new(),
        });
        for line in &lines[block.start..block.end] {
            if directive(line) == "BaseType" {
                for capture in quoted.captures_iter(line.split('#').next().unwrap_or("")) {
                    let name = capture[1].to_string();
                    if !entry.base_types.contains(&name) {
                        entry.base_types.push(name);
                    }
                }
            }
        }
    }
    for tier in tiers.values_mut() {
        tier.item_count = tier.base_types.len();
    }
    tiers.into_values().collect()
}

pub fn class_fit(class: &str) -> BuildFit {
    let (weapons, armours): (&[&str], &[&str]) = match class {
        "Warrior" => (&["onehandmaces", "twohandmaces", "shieldsar"], &["ar"]),
        "Ranger" => (&["bows", "quivers"], &["ev"]),
        "Huntress" => (&["spears", "bucklers"], &["ev"]),
        "Mercenary" => (&["crossbows"], &["arev"]),
        "Witch" => (&["wands", "sceptres", "foci"], &["es"]),
        "Monk" => (&["quarterstaves"], &["eves"]),
        "Druid" => (&["talismans", "staves"], &["ares"]),
        "Duelist" => (&["onehandswords", "twohandswords", "shieldsarev"], &["arev"]),
        "Shadow" => (&["daggers", "traps"], &["eves"]),
        _ => (&["wands", "staves", "foci"], &["es"]),
    };
    BuildFit {
        enabled: false,
        weapons: weapons.iter().map(|s| s.to_string()).collect(),
        armours: armours.iter().map(|s| s.to_string()).collect(),
    }
}

fn detected(class: Option<&str>, fit: BuildFit) -> Value {
    json!({ "class": class, "build_fit": fit, "classes": CLASSES, "weapons": WEAPONS, "armours": ARMOURS })
}

pub fn detect(call: impl Fn(&str, Value) -> Result<Value, String>) -> Value {
    let status = call("ping", Value::Null).unwrap_or(Value::Null);
    if status.get("buildLoaded").and_then(Value::as_bool) != Some(true) {
        return detected(None, BuildFit::default());
    }
    let Ok(build) = call("get_build", Value::Null) else {
        return detected(None, BuildFit::default());
    };
    let class = build.get("className").or_else(|| build.get("class")).and_then(Value::as_str);
    let mut fit = class.map(class_fit).unwrap_or_default();
    let mut weapons = BTreeSet::new();
    let slots = call("list_slots", Value::Null).unwrap_or(Value::Null);
    let items = call("get_items", Value::Null).unwrap_or(Value::Null);
    for item in items.get("items").and_then(Value::as_array).into_iter().flatten() {
        let equipped = slots.get("slots").and_then(Value::as_array).into_iter().flatten().find(|slot| {
            slot.get("itemId") == item.get("id")
                && slot.get("inactive").and_then(Value::as_bool) != Some(true)
                && slot.get("shown").and_then(Value::as_bool) != Some(false)
        });
        let slot = equipped.and_then(|s| s.get("slot")).and_then(Value::as_str).unwrap_or("");
        let weapon = ["Weapon 1", "Weapon 2", "Weapon 1 Swap", "Weapon 2 Swap"].contains(&slot);
        let item_type = item.get("type").and_then(Value::as_str).unwrap_or("");
        if weapon {
            add_weapon(&mut weapons, item_type);
        }
        let family = if slot == "Body Armour" {
            Some("Body Armour")
        } else if weapon && item_type == "Shield" {
            Some("Shield")
        } else {
            None
        };
        if let Some(family) = family {
            let bases = call("list_bases", json!({ "type": family, "query": item.get("baseName"), "limit": 100 }))
                .unwrap_or(Value::Null);
            let base = bases.get("bases").and_then(Value::as_array).into_iter().flatten()
                .find(|base| base.get("name") == item.get("baseName"));
            if let Some(base) = base {
                let armour = base.get("armour").unwrap_or(&Value::Null);
                let has = |key| armour.get(key).and_then(Value::as_f64).is_some_and(|v| v > 0.0);
                let tier = match (has("armour"), has("evasion"), has("energyShield")) {
                    (true, true, false) => "arev",
                    (true, false, true) => "ares",
                    (false, true, true) => "eves",
                    (true, false, false) => "ar",
                    (false, true, false) => "ev",
                    (false, false, true) => "es",
                    _ => "",
                };
                if family == "Body Armour" && !tier.is_empty() {
                    fit.armours = vec![tier.into()];
                }
                if family == "Shield" && ["ar", "arev", "ares"].contains(&tier) {
                    weapons.remove("shieldsar");
                    weapons.insert(format!("shields{tier}"));
                } else if family == "Shield" && tier == "ev" {
                    weapons.remove("shieldsar");
                    weapons.insert("bucklers".into());
                }
            }
        }
    }
    let summary = call("build_summary", Value::Null).unwrap_or(Value::Null);
    if let Some(main) = summary.get("mainSkill").and_then(Value::as_str) {
        let gems = call("list_gems", json!({ "query": main, "limit": 100, "maxLevel": 0 })).unwrap_or(Value::Null);
        let matching = gems.get("gems").and_then(Value::as_array).into_iter().flatten()
            .filter(|gem| gem.get("name").and_then(Value::as_str) == Some(main));
        for gem in matching {
            for weapon in gem.get("weapon").and_then(Value::as_str).unwrap_or("").split(',') {
                add_weapon(&mut weapons, weapon);
            }
        }
    }
    if !weapons.is_empty() {
        fit.weapons = weapons.into_iter().collect();
    }
    detected(class, fit)
}

fn add_weapon(out: &mut BTreeSet<String>, weapon: &str) {
    for part in weapon.split('&') {
        let name = part.split(':').next().unwrap_or(part).to_lowercase().replace([' ', '-'], "");
        let tier = match name.trim_end_matches('s') {
            "bow" => "bows",
            "crossbow" => "crossbows",
            "wand" => "wands",
            "focu" | "foci" => "foci",
            "sceptre" => "sceptres",
            "staff" | "stave" => "staves",
            "spear" => "spears",
            "buckler" | "parryingshield" => "bucklers",
            "onehandmace" => "onehandmaces",
            "twohandmace" => "twohandmaces",
            "onehandsword" | "sword" | "dualsword" => "onehandswords",
            "twohandsword" => "twohandswords",
            "dagger" | "dualdagger" => "daggers",
            "trap" | "traptool" => "traps",
            "talisman" | "idol" => "talismans",
            "quarterstaff" | "quarterstave" => "quarterstaves",
            "quiver" => "quivers",
            "shield" | "towershield" | "anyshield" | "armouredshield" => "shieldsar",
            "crestshield" => "shieldsares",
            "targe" => "shieldsarev",
            _ => continue,
        };
        out.insert(tier.into());
    }
}

static SETTINGS_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
static DOWNLOAD_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn settings_path(host: &dyn Host) -> Result<PathBuf, String> {
    Ok(host.dir(Dir::Config)?.join("settings.json"))
}

pub fn load(host: &dyn Host) -> Result<Settings, String> {
    let _lock = SETTINGS_LOCK.lock().map_err(|e| e.to_string())?;
    read_settings(host)
}

fn read_settings(host: &dyn Host) -> Result<Settings, String> {
    let path = settings_path(host)?;
    match std::fs::read_to_string(&path) {
        Ok(text) => {
            let settings: Settings = serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
            settings.validate()?;
            Ok(settings)
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Settings::default()),
        Err(e) => Err(e.to_string()),
    }
}

fn merge(target: &mut Value, patch: &Value) {
    if let (Some(target), Some(patch)) = (target.as_object_mut(), patch.as_object()) {
        for (key, value) in patch {
            if value.is_null() {
                target.remove(key);
            } else if let Some(old) = target.get_mut(key) {
                merge(old, value);
            } else {
                target.insert(key.clone(), value.clone());
            }
        }
    } else {
        *target = patch.clone();
    }
}

pub fn patch_settings(settings: Settings, mut patch: Value) -> Result<Settings, String> {
    if !patch.is_object() {
        return Err("Expected a settings object".into());
    }
    let mut value = serde_json::to_value(settings).map_err(|e| e.to_string())?;
    if patch.get("rules").is_some_and(Value::is_object) {
        let operations = patch.as_object_mut().unwrap().remove("rules").unwrap();
        if operations.as_object().unwrap().keys().any(|k| !["add", "replace", "remove"].contains(&k.as_str())) {
            return Err("Use rules.add, rules.replace or rules.remove".into());
        }
        let mut rules: Vec<Rule> = serde_json::from_value(value["rules"].clone()).map_err(|e| e.to_string())?;
        for (operation, entries) in operations.as_object().unwrap() {
            let entries = entries.as_array().ok_or("Rule operations take arrays")?;
            for entry in entries {
                if operation == "remove" {
                    let name = entry.as_str().ok_or("Remove rules by name")?;
                    rules.retain(|r| r.name != name);
                } else {
                    let rule: Rule = serde_json::from_value(entry.clone()).map_err(|e| e.to_string())?;
                    let at = rules.iter().position(|r| r.name == rule.name);
                    match (operation.as_str(), at) {
                        ("replace", Some(i)) => rules[i] = rule,
                        ("replace", None) => return Err(format!("No rule named {}", rule.name)),
                        ("add", Some(_)) => return Err(format!("Rule {} already exists", rule.name)),
                        _ => rules.push(rule),
                    }
                }
            }
        }
        value["rules"] = serde_json::to_value(rules).map_err(|e| e.to_string())?;
    }
    merge(&mut value, &patch);
    let settings: Settings = serde_json::from_value(value).map_err(|e| e.to_string())?;
    settings.validate()?;
    Ok(settings)
}

pub fn update(host: &dyn Host, patch: Value) -> Result<Settings, String> {
    let _lock = SETTINGS_LOCK.lock().map_err(|e| e.to_string())?;
    let settings = patch_settings(read_settings(host)?, patch)?;
    let path = settings_path(host)?;
    std::fs::create_dir_all(path.parent().unwrap()).map_err(|e| e.to_string())?;
    let text = serde_json::to_string_pretty(&settings).map_err(|e| e.to_string())?;
    host.write_atomic(&path, text.as_bytes())?;
    host.emit("changed", Value::Null);
    Ok(settings)
}

fn source(host: &dyn Host, settings: &Settings) -> Result<String, String> {
    settings.validate()?;
    let _lock = DOWNLOAD_LOCK.lock().map_err(|e| e.to_string())?;
    let index = STYLES.iter().position(|s| *s == settings.style).unwrap() * 7 + settings.strictness as usize;
    let (name, bytes, sha256) = manifest::FILES[index];
    let path = host.dir(Dir::Cache)?.join(SOURCE_COMMIT).join(name);
    let cached = std::fs::read(&path).ok().is_some_and(|data| {
        let digest: String = Sha256::digest(&data).iter().map(|b| format!("{b:02x}")).collect();
        data.len() as u64 == bytes && digest == sha256
    });
    if !cached {
        if path.exists() {
            std::fs::remove_file(&path).map_err(|e| e.to_string())?;
        }
        let url = format!("https://raw.githubusercontent.com/NeverSinkDev/NeverSink-Filter-for-PoE2/{SOURCE_COMMIT}/{name}");
        host.download(&url, &path, bytes, sha256)?;
    }
    std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))
}

fn steam_libraries(root: &Path, vdf: &str) -> Vec<PathBuf> {
    let mut libraries = vec![root.to_path_buf()];
    let paths = regex::Regex::new(r#""(?:path|[0-9]+)"\s*"((?:\\.|[^"\\])*)""#).unwrap();
    for capture in paths.captures_iter(vdf) {
        let path = PathBuf::from(capture[1].replace("\\\\", "\\").replace("\\\"", "\""));
        if path.is_absolute() && !libraries.contains(&path) {
            libraries.push(path);
        }
    }
    libraries
}

fn proton_folders(libraries: &[PathBuf]) -> Vec<PathBuf> {
    libraries.iter().flat_map(|library| ["Documents", "My Documents"].map(|documents| {
        library.join("steamapps/compatdata/2694490/pfx/drive_c/users/steamuser").join(documents).join("My Games/Path of Exile 2")
    })).collect()
}

fn allowed_folder(path: &Path) -> Result<(), String> {
    let resolved = path.canonicalize().map_err(|e| format!("{}: {e}", path.display()))?;
    if path.components().chain(resolved.components()).any(|c| c.as_os_str().to_string_lossy().eq_ignore_ascii_case("OnlineFilters")) {
        return Err("Choose the local filter folder, outside OnlineFilters".into());
    }
    if !resolved.is_dir() {
        return Err("Choose an existing folder".into());
    }
    Ok(())
}

pub fn folders(host: &dyn Host, settings: &Settings) -> Vec<PathBuf> {
    let mut candidates = Vec::new();
    if let Some(folder) = &settings.folder {
        candidates.push(PathBuf::from(folder));
    }
    if cfg!(target_os = "windows") {
        if let Ok(documents) = host.dir(Dir::Documents) {
            candidates.push(documents.join("My Games/Path of Exile 2"));
        }
    } else if let Ok(home) = host.dir(Dir::Home) {
        if cfg!(target_os = "macos") {
            candidates.push(home.join("Library/Application Support/Path of Exile 2"));
        } else {
            let roots = [
                home.join(".steam/steam"),
                home.join(".local/share/Steam"),
                home.join(".var/app/com.valvesoftware.Steam/.local/share/Steam"),
            ];
            for root in roots {
                let vdf = std::fs::read_to_string(root.join("steamapps/libraryfolders.vdf")).unwrap_or_default();
                candidates.extend(proton_folders(&steam_libraries(&root, &vdf)));
            }
        }
    }
    let mut found = Vec::new();
    for path in candidates {
        if allowed_folder(&path).is_ok() {
            let resolved = path.canonicalize().unwrap();
            if !found.iter().any(|p: &PathBuf| p.canonicalize().ok() == Some(resolved.clone())) {
                found.push(path);
            }
        }
    }
    found
}

pub fn inspect(host: &dyn Host, build_loaded: Option<bool>) -> Result<Value, String> {
    inspect_items(host, build_loaded, 5)
}

fn limit_items(tiers: &mut [Tier], limit: usize) {
    for tier in tiers {
        tier.base_types.truncate(limit);
    }
}

fn inspect_items(host: &dyn Host, build_loaded: Option<bool>, limit: usize) -> Result<Value, String> {
    let settings = load(host)?;
    let detected = if build_loaded == Some(false) {
        detected(None, BuildFit::default())
    } else {
        detect(|method, params| host.engine(method, params))
    };
    let source = source(host, &settings)?;
    let effective = apply(&source, &settings);
    let mut tiers = groups(&effective);
    let mut previews = groups(&source);
    let catalog = rare_catalog(&source, &settings);
    let changes = summarize_changes(&source, &settings);
    limit_items(&mut tiers, limit);
    limit_items(&mut previews, limit);
    let version = source.lines().find_map(|line| line.strip_prefix("# VERSION:")).map(str::trim).unwrap_or(SOURCE_COMMIT);
    Ok(json!({
        "settings": settings,
        "detected": detected,
        "groups": tiers,
        "previews": previews,
        "rare_bases_catalog": catalog,
        "changes": changes,
        "endgame_weapon_classes": ENDGAME_WEAPON_CLASSES,
        "source_version": version,
        "folders": folders(host, &settings),
        "colours": COLOURS,
        "shapes": SHAPES,
    }))
}

pub fn save(host: &dyn Host, path: Option<String>) -> Result<String, String> {
    let settings = load(host)?;
    let target = match path {
        Some(path) => PathBuf::from(path),
        None => {
            let folders = folders(host, &settings);
            let folder = folders.first()
                .ok_or("No game folder found; choose a folder in Tools > Loot filter, or supply an absolute path")?;
            folder.join(&settings.file_name)
        }
    };
    if !target.is_absolute() || target.extension().and_then(|s| s.to_str()) != Some("filter") {
        return Err("Choose an absolute .filter path".into());
    }
    allowed_folder(target.parent().ok_or("Missing parent folder")?)?;
    if target.is_symlink() {
        return Err("Choose a file that is not a symbolic link".into());
    }
    let source = source(host, &settings)?;
    let license = include_str!("LICENSE").lines().map(|line| format!("# {line}\n")).collect::<String>();
    let output = format!(
        "# NeverSink's filter (MIT)\n# Customised with PoB Redux (https://pobredux.com)\n# Strictness: {} / Style: {}\n# Source: {SOURCE_COMMIT}\n{license}\n{}",
        settings.strictness, settings.style, apply(&source, &settings)
    );
    host.write_atomic(&target, output.as_bytes())?;
    Ok(target.to_string_lossy().into_owned())
}

fn obj(props: Value, required: &[&str]) -> Value {
    let mut m = Map::new();
    m.insert("type".into(), json!("object"));
    m.insert("properties".into(), props);
    if !required.is_empty() {
        m.insert("required".into(), json!(required));
    }
    Value::Object(m)
}

fn prop(ty: &str, desc: &str) -> Value {
    json!({ "type": ty, "description": desc })
}

fn none() -> Value {
    json!({ "type": "object", "properties": {}, "additionalProperties": false })
}

fn loot_filter_schema() -> Value {
    let colour = json!({ "type": ["array", "null"], "items": { "type": "integer", "minimum": 0, "maximum": 255 }, "minItems": 4, "maxItems": 4 });
    let effect = |properties: Value, required: &[&str]| json!({ "anyOf": [{ "type": "string", "enum": ["none"] }, { "type": "null" }, { "type": "object", "properties": properties, "required": required, "additionalProperties": false }] });
    let look = json!({
        "text": colour, "border": colour, "background": colour,
        "font_size": { "type": ["integer", "null"], "minimum": 18, "maximum": 45 },
        "beam": effect(json!({ "colour": { "enum": COLOURS }, "temporary": { "type": "boolean" } }), &["colour", "temporary"]),
        "icon": effect(json!({ "size": { "type": "integer", "minimum": 0, "maximum": 2 }, "colour": { "enum": COLOURS }, "shape": { "enum": SHAPES } }), &["size", "colour", "shape"]),
        "sound": effect(json!({ "id": { "type": "integer", "minimum": 1, "maximum": 16 }, "volume": { "type": "integer", "minimum": 0, "maximum": 300 } }), &["id", "volume"]),
    });
    let strings = json!({ "type": "array", "items": { "type": "string" } });
    let rule = json!({ "type": "object", "properties": {
        "name": { "type": "string" }, "action": { "enum": ["show", "hide", "highlight"] }, "base_types": strings, "classes": strings,
        "rarity": { "enum": ["Normal", "Magic", "Rare", "Unique", null] }, "min_item_level": { "type": ["integer", "null"], "minimum": 0, "maximum": 255 },
        "look": { "type": "object", "properties": look, "additionalProperties": false },
    }, "required": ["name", "action"], "additionalProperties": false });
    let rules = json!({ "type": "array", "items": { "$ref": "#/$defs/rule" } });
    let mut tier = look;
    tier["show"] = json!({ "type": ["boolean", "null"] });
    let mut schema = obj(json!({
        "strictness": { "type": "integer", "minimum": 0, "maximum": 6 },
        "style": { "enum": STYLES },
        "build_fit": { "type": "object", "properties": { "enabled": { "type": "boolean" }, "weapons": { "type": "array", "items": { "enum": WEAPONS } }, "armours": { "type": "array", "items": { "enum": ARMOURS } } }, "additionalProperties": false },
        "endgame_fit": { "type": "object", "properties": {
            "enabled": { "type": "boolean" },
            "prioritize_selected": { "type": "boolean" },
            "highlight_weapons": { "type": "boolean" },
            "show_any_t4_t5": { "type": "boolean" },
            "show_best_other_classes": { "type": "boolean" },
            "hide_crafting_below_82": { "type": "boolean" },
            "only_best_basetypes": { "type": "boolean" },
            "hide_untiered_rares": { "type": "boolean" },
            "hide_untiered_magics": { "type": "boolean" },
        }, "additionalProperties": false },
        "endgame_hide": { "type": "object", "properties": {
            "rare_weapons": { "type": "array", "items": { "enum": ENDGAME_WEAPON_CLASSES } },
            "rare_armours": { "type": "array", "items": { "enum": ARMOURS } },
            "crafting_weapons": { "type": "array", "items": { "enum": ENDGAME_WEAPON_CLASSES } },
            "crafting_armours": { "type": "array", "items": { "enum": ARMOURS } },
        }, "additionalProperties": false },
        "rare_bases": { "type": "object", "additionalProperties": { "enum": ["a", "b", "c", "d", "untiered", "hide", null] } },
        "ssf": { "type": "object", "properties": {
            "enabled": { "type": "boolean" },
            "keep_crafting_currency": { "type": "boolean" },
            "keep_runes": { "type": "boolean" },
            "keep_salvageable": { "type": "boolean" },
            "keep_league_mats": { "type": "boolean" },
            "hide_chancing_bases": { "type": "boolean" },
        }, "additionalProperties": false },
        "tiers": { "type": "object", "additionalProperties": { "type": ["object", "null"], "properties": tier, "additionalProperties": false } },
        "rules": { "anyOf": [rules, { "type": "object", "properties": { "add": rules, "replace": rules, "remove": strings }, "additionalProperties": false }] },
        "folder": prop("string", "Remember this existing local filter folder"),
        "file_name": prop("string", "File name ending in .filter (default PoB Redux.filter)"),
    }), &[]);
    schema["$defs"] = json!({ "rule": rule });
    schema
}

pub struct LootFilter;

pub static PLUGIN: LootFilter = LootFilter;

static TOPICS: &[Topic] = &[Topic {
    slug: "loot-filters",
    covers: "PoE2 loot filter: strictness, style, hide and highlight rules, sounds, fit to build, saving to game",
    text: include_str!("../library/17-loot-filters.md"),
}];

fn poe2(host: &dyn Host) -> Result<(), String> {
    if host.game() != Game::Poe2 {
        return Err("Loot filters are available for Path of Exile 2".into());
    }
    Ok(())
}

fn optional_path(args: &Value) -> Result<Option<String>, String> {
    match args.get("path") {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(path)) => Ok(Some(path.clone())),
        _ => Err("path must be a string".into()),
    }
}

impl Plugin for LootFilter {
    fn id(&self) -> &'static str {
        "loot-filter"
    }

    fn games(&self) -> &'static [Game] {
        &[Game::Poe2]
    }

    fn command(&self, host: &dyn Host, name: &str, args: Value) -> Result<Value, String> {
        poe2(host)?;
        match name {
            "loot_filter_get" => {
                let build_loaded = args.get("buildLoaded").map(|v| v.as_bool().ok_or("buildLoaded must be a boolean")).transpose()?;
                inspect_items(host, build_loaded, usize::MAX)
            }
            "loot_filter_set" => {
                let settings = update(host, args.get("patch").cloned().ok_or("patch is required")?)?;
                serde_json::to_value(settings).map_err(|e| e.to_string())
            }
            "loot_filter_save" => save(host, optional_path(&args)?).map(Value::String),
            "loot_filter_class" => {
                let class = args.get("class").and_then(Value::as_str).filter(|class| CLASSES.contains(class)).ok_or("Unknown class")?;
                serde_json::to_value(class_fit(class)).map_err(|e| e.to_string())
            }
            "loot_filter_test" => {
                let item = args.get("item").and_then(Value::as_str).ok_or("item text is required")?;
                let area = args.get("areaLevel").and_then(Value::as_u64).map(|n| n.min(255) as u8);
                let settings = load(host)?;
                let source = source(host, &settings)?;
                let effective = apply(&source, &settings);
                serde_json::to_value(test_item(&effective, item, area)).map_err(|e| e.to_string())
            }
            _ => Err(format!("loot-filter has no command {name}")),
        }
    }

    fn tools(&self, game: Game) -> Vec<ToolSpec> {
        if game != Game::Poe2 {
            return Vec::new();
        }
        let ro = |name, description: &str, schema| ToolSpec {
            name, description: description.into(), schema,
            read_only: true, idempotent: false, open_world: false, assistant: true,
        };
        let rw = |name, description: &str, schema| ToolSpec {
            read_only: false, idempotent: true, ..ro(name, description, schema)
        };
        let mut tools = vec![
            ro("get_loot_filter", "Read the PoE2 loot filter: global settings (strictness, style, build_fit, endgame_fit, endgame_hide, rare_bases, ssf), detected build fit, active changes summary, endgame weapon classes, and groups/tiers with section id, type, tier, label, shown, real look, item count and first five BaseTypes. Downloads the pinned NeverSink source on first use, then works offline. Read library topic loot-filters for examples.", none()),
            rw("set_loot_filter", "Partially update the PoE2 loot filter's global settings: strictness, style, build_fit, endgame_fit presets, endgame_hide (rare/crafting weapon classes & armours), rare_bases (BaseType -> a/b/c/d/untiered/hide/null), ssf self-crafting mode, tiers (type|tier), and custom rules. Null resets a tier, look field, or rare_bases entry. First matching rule wins. UI refreshes immediately.", loot_filter_schema()),
            rw("save_loot_filter", "Write the customised PoE2 loot filter to the detected or remembered game folder, or an absolute .filter path. If no folder is found, ask the player to choose one in Tools > Loot filter. Returns the path; select it in Options → Game → Item Filter and reload. Never writes into OnlineFilters.", obj(json!({ "path": prop("string", "Optional absolute .filter file path") }), &[])),
            ro("test_loot_filter_item", "Simulate pasted PoE2 item text (Ctrl+C from game) against the current effective loot filter and return Show/Hide, matched rule or $type/$tier, section, and parsed item stats.", obj(json!({
                "item": prop("string", "Pasted PoE2 item text from clipboard"),
                "area_level": { "type": "integer", "minimum": 1, "maximum": 255, "description": "Optional area level override (defaults to item level)" },
            }), &["item"])),
        ];
        tools[0].open_world = true;
        tools
    }

    fn call_tool(&self, host: &dyn Host, name: &str, args: Map<String, Value>) -> Result<ToolOutput, ToolError> {
        poe2(host).map_err(ToolError::Failed)?;
        let (value, changed) = match name {
            "get_loot_filter" => {
                let mut value = inspect(host, None).map_err(ToolError::Failed)?;
                if let Some(fields) = value.as_object_mut() {
                    fields.remove("previews");
                    fields.remove("rare_bases_catalog");
                }
                (value, false)
            }
            "set_loot_filter" => {
                let settings = update(host, Value::Object(args)).map_err(ToolError::Invalid)?;
                (serde_json::to_value(settings).map_err(|e| ToolError::Failed(e.to_string()))?, true)
            }
            "save_loot_filter" => {
                let path = match args.get("path") {
                    None => None,
                    Some(Value::String(path)) => Some(path.clone()),
                    _ => return Err(ToolError::Invalid("path must be a string".into())),
                };
                (json!({ "path": save(host, path).map_err(ToolError::Failed)? }), true)
            }
            "test_loot_filter_item" => {
                let item = args.get("item").and_then(Value::as_str).ok_or_else(|| ToolError::Invalid("item must be a string".into()))?;
                let area = match args.get("area_level") {
                    None | Some(Value::Null) => None,
                    Some(v) => Some(v.as_u64().ok_or_else(|| ToolError::Invalid("area_level must be an integer".into()))?.min(255) as u8),
                };
                let settings = load(host).map_err(ToolError::Failed)?;
                let source = source(host, &settings).map_err(ToolError::Failed)?;
                let effective = apply(&source, &settings);
                (serde_json::to_value(test_item(&effective, item, area)).map_err(|e| ToolError::Failed(e.to_string()))?, false)
            }
            _ => return Err(ToolError::Failed(format!("loot-filter has no tool {name}"))),
        };
        Ok(ToolOutput { value, changed })
    }

    fn instructions(&self, game: Game) -> Option<&'static str> {
        (game == Game::Poe2).then_some("For PoE2 loot filters, get_loot_filter reads settings, build-fit choices and active changes; set_loot_filter edits endgame presets, SSF mode, hidden classes, rare BaseType ranks, tiers and rules; test_loot_filter_item simulates pasted items; and save_loot_filter writes to disk. Read library topic loot-filters for player wording.")
    }

    fn topics(&self, game: Game) -> &'static [Topic] {
        if game == Game::Poe2 { TOPICS } else { &[] }
    }

    fn guide(&self, game: Game) -> Option<&'static str> {
        (game == Game::Poe2).then_some(include_str!("../library/guide.md"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = include_str!("sample.filter");

    #[test]
    fn sections_group_player_items_before_advanced_rules() {
        let cases = [
            ("currency", "currency"),
            ("currency->catalysts", "currency"),
            ("specialcurrency->wombgifts", "currency"),
            ("currency->splinter", "fragments"),
            ("uniques", "uniques"),
            ("unique->future", "uniques"),
            ("waystone->hiders", "waystones"),
            ("maplike->special", "waystones"),
            ("miscmapitemsextra", "waystones"),
            ("fragments->generic", "fragments"),
            ("relics->generic", "fragments"),
            ("gems->lineage", "gems"),
            ("sockets->general", "socketables"),
            ("jewels->generic", "jewels"),
            ("endgame->flasks", "flasks"),
            ("leveling->flasks->life", "flasks"),
            ("leveling->charms", "flasks"),
            ("gold", "gold"),
            ("rr", "endgame_rares"),
            ("rr->jewellery", "endgame_rares"),
            ("ut->rare", "endgame_rares"),
            ("ut->magic", "endgame_rares"),
            ("endgame->salvagable", "endgame_rares"),
            ("leveling->rare->weapons", "campaign"),
            ("xenotiering", "other"),
            ("future->unknown", "other"),
        ];
        for (group, section) in cases {
            let source = format!("Show # $type->{group} $tier->s\n\tBaseType == \"Example\"\n");
            let tiers = groups(&source);
            assert_eq!(tiers[0].section, section, "{group}");
            assert_eq!(tiers[0].base_types, vec!["Example"]);
        }
    }

    #[test]
    fn tags_and_round_trip() {
        let tiers = groups(SAMPLE);
        assert!(tiers.iter().any(|tier| tier.r#type == "leveling->rare->weapons" && tier.tier == "bows"));
        assert_eq!(apply(SAMPLE, &Settings::default()), SAMPLE);
        let crlf = SAMPLE.replace('\n', "\r\n");
        assert_eq!(apply(&crlf, &Settings::default()), crlf);
        assert_eq!(apply(SAMPLE.trim_end(), &Settings::default()), SAMPLE.trim_end());
        let settings: Settings = serde_json::from_value(json!({
            "tiers": { "currency|s": { "show": false, "font_size": 40 } },
        })).unwrap();
        settings.validate().unwrap();
    }

    #[test]
    fn class_defaults_validate_and_known_types_exist_in_the_source() {
        for class in CLASSES {
            let settings = Settings { build_fit: class_fit(class), ..Settings::default() };
            settings.validate().unwrap_or_else(|error| panic!("{class}: {error}"));
        }
        let tiers = groups(SAMPLE);
        for (family, ids) in [("weapons", WEAPONS), ("armours", ARMOURS)] {
            let group = format!("leveling->rare->{family}");
            for id in ids {
                assert!(tiers.iter().any(|tier| tier.r#type == group && tier.tier == *id), "missing {family}/{id}");
            }
        }
    }

    #[test]
    fn tier_visibility_and_look_only_change_matching_blocks() {
        let mut settings = Settings::default();
        let look = Look { font_size: Some(45), text: Some([1, 2, 3, 4]), ..Look::default() };
        settings.tiers.insert("leveling->rare->weapons|bows".into(), TierOverride { show: Some(false), look });
        let out = apply(SAMPLE, &settings);
        assert!(out.contains("Hide # %D4 $type->leveling->rare->weapons $tier->bows"));
        assert!(out.contains("Show # %D4 $type->leveling->rare->weapons $tier->wands"));
        let tier = groups(&out).into_iter().find(|tier| tier.tier == "bows").unwrap();
        assert_eq!(tier.look.font_size, Some(45));
        assert_eq!(tier.look.text, Some([1, 2, 3, 4]));
        assert_eq!(out.matches("SetFontSize 45").count(), SAMPLE.matches("SetFontSize 45").count() + 1);
        assert!(out.ends_with("\tClass \"Future Weapon\"\n"));
    }

    fn highlight_rule() -> Rule {
        Rule {
            name: "My items".into(),
            action: "highlight".into(),
            base_types: vec!["Hinekora's Lock".into()],
            classes: vec!["Stackable Currency".into()],
            rarity: Some("Normal".into()),
            min_item_level: Some(20),
            look: Look::default(),
        }
    }

    #[test]
    fn custom_rules_win_and_quote_values_as_is() {
        let settings = Settings { rules: vec![highlight_rule()], ..Settings::default() };
        settings.validate().unwrap();
        let out = apply(SAMPLE, &settings);
        let header = out.find("OVERRIDE AREA").unwrap();
        let custom = out.find("Show # PoB Redux").unwrap();
        assert!(header < custom && custom < out.find("$type->").unwrap());
        assert!(out.contains("BaseType == \"Hinekora's Lock\""));
        assert!(out.contains("Class == \"Stackable Currency\""));
        assert!(out.contains("Rarity == Normal\n\tItemLevel >= 20"));
        assert!(out.contains("PlayEffect White"));
        assert!(out.contains("MinimapIcon 0 White Star"));
    }

    #[test]
    fn custom_rules_precede_file_comments_when_override_header_is_missing() {
        let source = "# A file without an override area\n\nShow # $type->currency $tier->s\n";
        let settings = Settings { rules: vec![highlight_rule()], ..Settings::default() };
        let out = apply(source, &settings);
        assert!(out.starts_with("\nShow # PoB Redux: My items\n"));
        assert!(out.find("Show # PoB Redux").unwrap() < out.find("# A file").unwrap());
        assert!(out.ends_with(source));
    }

    #[test]
    fn quotes_and_backslashes_are_rejected_in_rule_text() {
        for text in ["A \"quoted\" name", "A \\ name"] {
            for field in ["name", "base_types", "classes"] {
                let mut rule = serde_json::to_value(highlight_rule()).unwrap();
                rule[field] = if field == "name" {
                    json!(text)
                } else {
                    json!([text])
                };
                let settings: Settings = serde_json::from_value(json!({ "rules": [rule] })).unwrap();
                assert!(settings.validate().unwrap_err().contains("without quotes or backslashes"));
            }
        }
    }

    #[test]
    fn fit_preserves_strictness_hides_unused_types_and_leaves_unknown_alone() {
        let mut fit = class_fit("Ranger");
        fit.enabled = true;
        let settings = Settings { build_fit: fit, ..Settings::default() };
        let source = SAMPLE.replace(
            "Show # %D4 $type->leveling->rare->weapons $tier->bows",
            "Hide # %D4 $type->leveling->rare->weapons $tier->bows",
        );
        let out = apply(&source, &settings);
        assert!(out.contains("Hide # %D4 $type->leveling->rare->weapons $tier->wands"));
        assert!(out.contains("Hide # %D4 $type->leveling->rare->weapons $tier->bows"));
        assert!(out.contains("Show # %D4 $type->leveling->rare->weapons $tier->quivers"));
        assert!(out.contains("Show # $type->leveling->rare->weapons $tier->futureweapon"));
        let bow = groups(&out).into_iter().find(|tier| tier.tier == "bows").unwrap();
        assert!(!bow.shown);
        assert_eq!(bow.look.font_size, Some(44));
    }

    #[test]
    fn section_comments_stay_outside_blocks() {
        let source = "Show # $type->currency $tier->s\n\tSetFontSize 40\n\n# Section\n# Keep me\n\nHide # $type->currency $tier->e\n";
        let parsed = blocks(&source.split_inclusive('\n').collect::<Vec<_>>());
        assert_eq!(parsed[0].end, 3);
        let mut settings = Settings::default();
        let look = Look { border: Some([1, 2, 3, 255]), ..Look::default() };
        settings.tiers.insert("currency|s".into(), TierOverride { look, ..TierOverride::default() });
        let out = apply(source, &settings);
        assert!(out.find("SetBorderColor").unwrap() < out.find("# Section").unwrap());
    }

    #[test]
    fn rejects_invalid_settings_and_injected_lines() {
        let invalid = [
            json!({ "strictness": 7 }),
            json!({ "style": "customsounds" }),
            json!({ "tiers": { "currency|s": { "typo": true } } }),
            json!({ "tiers": { "currency|s": { "font_size": 46 } } }),
            json!({ "tiers": { "currency|s": { "sound": { "id": 17, "volume": 100 } } } }),
            json!({ "rules": [{ "name": "bad\nShow", "action": "hide", "classes": ["Rings"] }] }),
        ];
        for value in invalid {
            assert!(serde_json::from_value::<Settings>(value).map(|s| s.validate().is_err()).unwrap_or(true));
        }
    }

    #[test]
    #[cfg(unix)]
    fn detects_all_proton_libraries_from_vdf() {
        let vdf = r#""libraryfolders" { "0" { "path" "/home/player/.steam/steam" } "1" { "path" "/mnt/Steam Library" } "2" "/games/steam" }"#;
        let libraries = steam_libraries(Path::new("/home/player/.steam/steam"), vdf);
        assert_eq!(libraries.len(), 3);
        let paths = proton_folders(&libraries);
        assert_eq!(paths.len(), 6);
        let documents = PathBuf::from(
            "/mnt/Steam Library/steamapps/compatdata/2694490/pfx/drive_c/users/steamuser/Documents/My Games/Path of Exile 2",
        );
        assert!(paths.contains(&documents));
        assert!(paths.iter().any(|path| path.to_string_lossy().contains("My Documents")));
    }

    #[test]
    fn partial_updates_keep_other_fields_and_support_rule_operations() {
        let settings = patch_settings(Settings::default(), json!({
            "tiers": { "currency|s": { "show": false, "font_size": 40 } },
        })).unwrap();
        let settings = patch_settings(settings, json!({ "tiers": { "currency|s": { "text": [1, 2, 3, 255] } } })).unwrap();
        assert_eq!(settings.tiers["currency|s"].show, Some(false));
        assert_eq!(settings.tiers["currency|s"].look.font_size, Some(40));
        let settings = patch_settings(settings, json!({
            "tiers": { "currency|s": null },
            "rules": { "add": [{ "name": "Rings", "action": "hide", "classes": ["Rings"] }] },
        })).unwrap();
        assert!(settings.tiers.is_empty());
        let replacement = json!({ "rules": { "replace": [{ "name": "Rings", "action": "show", "classes": ["Rings"] }] } });
        let settings = patch_settings(settings, replacement).unwrap();
        assert_eq!(settings.rules[0].action, "show");
        let duplicate = json!({ "rules": { "add": [{ "name": "Rings", "action": "hide", "classes": ["Rings"] }] } });
        assert!(patch_settings(settings.clone(), duplicate).is_err());
        let settings = patch_settings(settings, json!({ "rules": { "remove": ["Rings"] } })).unwrap();
        assert!(settings.rules.is_empty());
    }

    #[test]
    fn no_build_returns_no_class_and_never_reads_build_data() {
        let detected = detect(|method, _| {
            assert_eq!(method, "ping");
            Ok(json!({ "buildLoaded": false }))
        });
        assert!(detected["class"].is_null());
        assert_eq!(detected["build_fit"], serde_json::to_value(BuildFit::default()).unwrap());
    }

    #[test]
    fn fits_equipped_weapons_main_skill_and_body_base() {
        let detected = detect(|method, params| {
            Ok(match method {
                "ping" => json!({ "buildLoaded": true }),
                "get_build" => json!({ "className": "Warrior" }),
                "list_slots" => json!({ "slots": [
                    { "slot": "Weapon 1", "itemId": 1, "inactive": false, "shown": true },
                    { "slot": "Weapon 1 Swap", "itemId": 2, "inactive": true },
                    { "slot": "Body Armour", "itemId": 3, "inactive": false, "shown": true },
                    { "slot": "Weapon 2", "itemId": 4, "inactive": false, "shown": true },
                ] }),
                "get_items" => json!({ "items": [
                    { "id": 1, "type": "Bow" },
                    { "id": 2, "type": "Crossbow" },
                    { "id": 3, "baseName": "Test Body" },
                    { "id": 4, "type": "Shield", "baseName": "Test Shield" },
                ] }),
                "list_bases" if params["type"] == "Shield" => json!({ "bases": [
                    { "name": "Test Shield", "armour": { "armour": 10, "energyShield": 5 } },
                ] }),
                "list_bases" => json!({ "bases": [
                    { "name": "Test Body", "armour": { "armour": 10, "evasion": 5, "energyShield": null } },
                ] }),
                "build_summary" => json!({ "mainSkill": "Test Skill" }),
                "list_gems" => json!({ "gems": [
                    { "name": "Test Skill", "weapon": "Spear, Quarterstaff" },
                    { "name": "Test Skill Support", "weapon": "Wand" },
                ] }),
                _ => Value::Null,
            })
        });
        assert_eq!(detected["class"], "Warrior");
        assert_eq!(detected["build_fit"]["weapons"], json!(["bows", "quarterstaves", "shieldsares", "spears"]));
        assert_eq!(detected["build_fit"]["armours"], json!(["arev"]));
        let mut parsed = BTreeSet::new();
        for w in ["One Hand Sword", "Two Hand Sword", "Dagger & Parrying Shield", "Trap"] {
            add_weapon(&mut parsed, w);
        }
        assert_eq!(
            parsed.into_iter().collect::<Vec<_>>(),
            vec!["bucklers", "daggers", "onehandswords", "traps", "twohandswords"],
        );
        assert_eq!(class_fit("Duelist").weapons, vec!["onehandswords", "twohandswords", "shieldsarev"]);
        assert_eq!(class_fit("Shadow").weapons, vec!["daggers", "traps"]);
    }

    #[test]
    fn manifest_has_every_style_and_strictness() {
        assert_eq!(SOURCE_COMMIT.len(), 40);
        assert!(SOURCE_COMMIT.chars().all(|c| c.is_ascii_hexdigit()));
        let files = manifest::FILES;
        assert_eq!(files.len(), STYLES.len() * 7);
        for (style, names) in STYLES.iter().zip(files.chunks(7)) {
            for (level, (name, bytes, hash)) in names.iter().enumerate() {
                assert!(name.contains(&format!(" - {level}-")));
                assert!(*bytes > 100_000 && hash.len() == 64);
                if *style != "default" {
                    assert!(name.starts_with(&format!("(STYLE) {}/", style.to_uppercase())));
                }
            }
        }
    }

    #[test]
    fn previews_read_the_real_colours_and_effects() {
        let tiers = groups(SAMPLE);
        let currency = tiers.iter().find(|tier| tier.r#type == "currency" && tier.tier == "s").unwrap();
        assert_eq!(currency.look.text, Some([255, 0, 0, 255]));
        assert_eq!(currency.look.background, Some([255, 255, 255, 255]));
        assert_eq!(currency.look.font_size, Some(45));
        assert!(matches!(&currency.look.sound, Some(Effect::Value(Sound { id: 6, volume: 300 }))));
        assert_eq!(currency.item_count, currency.base_types.len());
        assert!(currency.base_types.len() > 5);
        let mut compact = groups(SAMPLE);
        limit_items(&mut compact, 5);
        let currency = compact.iter().find(|tier| tier.r#type == "currency" && tier.tier == "s").unwrap();
        assert_eq!(currency.base_types.len(), 5);
        assert!(currency.item_count > currency.base_types.len());
    }

    #[test]
    fn shared_tiers_replace_all_effect_directives() {
        let source = "Show # $type->currency $tier->s\n\tBaseType == \"A\"\n\tPlayAlertSoundPositional 6 300\n\tCustomAlertSound \"a.mp3\"\n\tPlayEffect Red\n\tMinimapIcon 0 Red Star\n\nShow # $type->currency $tier->s\n\tBaseType == \"B\"\n\tPlayAlertSound 6 300\n";
        let settings: Settings = serde_json::from_value(json!({ "tiers": { "currency|s": {
            "show": false, "sound": { "id": 2, "volume": 200 }, "beam": "none", "icon": "none",
        } } })).unwrap();
        let out = apply(source, &settings);
        assert_eq!(out.matches("Hide #").count(), 2);
        assert_eq!(out.matches("PlayAlertSound 2 200").count(), 2);
        assert!(!out.contains("Positional") && !out.contains("CustomAlertSound"));
        assert_eq!(out.matches("PlayEffect None").count(), 2);
        assert_eq!(out.matches("MinimapIcon -1").count(), 2);
        let tiers = groups(&out);
        assert_eq!(tiers.len(), 1);
        assert_eq!(tiers[0].item_count, 2);
        assert_eq!(tiers[0].base_types, vec!["A", "B"]);
    }

    #[test]
    fn online_filters_and_redirects_cannot_be_install_targets() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap()
            .join("target").join(format!("loot-filter-paths-{}", std::process::id()));
        let online = root.join("OnlineFilters");
        std::fs::create_dir_all(&online).unwrap();
        assert!(allowed_folder(&root).is_ok());
        assert!(allowed_folder(&online).is_err());
        #[cfg(unix)]
        {
            let alias = root.join("alias");
            std::os::unix::fs::symlink(&online, &alias).unwrap();
            assert!(allowed_folder(&alias).is_err());
        }
        std::fs::remove_dir_all(root).unwrap();
    }

    struct TestHost {
        root: PathBuf,
        game: Game,
        calls: std::sync::Mutex<Vec<String>>,
        writes: std::sync::Mutex<Vec<PathBuf>>,
        fail_write: bool,
    }

    impl TestHost {
        fn new() -> Self {
            static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
            let root = std::env::temp_dir().join(format!("pobredux-loot-filter-{}-{}", std::process::id(), NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
            std::fs::create_dir_all(&root).unwrap();
            Self { root, game: Game::Poe2, calls: Default::default(), writes: Default::default(), fail_write: false }
        }
    }

    impl Drop for TestHost {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.root);
        }
    }

    impl Host for TestHost {
        fn game(&self) -> Game {
            self.game
        }

        fn engine(&self, method: &str, _: Value) -> Result<Value, String> {
            self.calls.lock().unwrap().push(method.into());
            assert_eq!(method, "ping");
            Ok(json!({ "buildLoaded": false }))
        }

        fn dir(&self, dir: Dir) -> Result<PathBuf, String> {
            let path = self.root.join(match dir {
                Dir::Config => "config",
                Dir::Data => "data",
                Dir::Cache => "cache",
                Dir::Documents => "documents",
                Dir::Home => "home",
            });
            std::fs::create_dir_all(&path).map_err(|e| e.to_string())?;
            Ok(path)
        }

        fn download(&self, url: &str, dest: &Path, bytes: u64, sha256: &str) -> Result<(), String> {
            let (name, size, hash) = manifest::FILES.iter().find(|(name, _, _)| url.ends_with(name)).unwrap();
            assert_eq!((bytes, sha256), (*size, *hash));
            assert_eq!(url, format!("https://raw.githubusercontent.com/NeverSinkDev/NeverSink-Filter-for-PoE2/{SOURCE_COMMIT}/{name}"));
            assert_eq!(dest, self.dir(Dir::Cache)?.join(SOURCE_COMMIT).join(name));
            assert!(!dest.exists(), "discard corrupt cache entries before downloading");
            self.calls.lock().unwrap().push("download".into());
            std::fs::create_dir_all(dest.parent().unwrap()).unwrap();
            std::fs::write(dest, SAMPLE).map_err(|e| e.to_string())
        }

        fn write_atomic(&self, path: &Path, bytes: &[u8]) -> Result<(), String> {
            if self.fail_write {
                return Err("write failed".into());
            }
            self.writes.lock().unwrap().push(path.to_path_buf());
            let tmp = path.with_extension("tmp");
            std::fs::write(&tmp, bytes).map_err(|e| e.to_string())?;
            std::fs::rename(tmp, path).map_err(|e| e.to_string())
        }

        fn emit(&self, event: &str, payload: Value) {
            assert_eq!(event, "changed");
            assert!(payload.is_null());
            self.calls.lock().unwrap().push(event.into());
        }
    }

    #[test]
    fn commands_use_plugin_settings_host_downloads_and_full_item_lists() {
        let host = TestHost::new();
        let patch = json!({ "tiers": { "currency|s": { "sound": { "id": 2, "volume": 200 } } } });
        let saved = PLUGIN.command(&host, "loot_filter_set", json!({ "patch": patch })).unwrap();
        assert_eq!(saved["tiers"]["currency|s"]["sound"]["id"], 2);
        let config = host.dir(Dir::Config).unwrap().join("settings.json");
        assert_eq!(serde_json::from_str::<Value>(&std::fs::read_to_string(&config).unwrap()).unwrap(), saved);
        assert_eq!(*host.calls.lock().unwrap(), ["changed"]);
        assert_eq!(*host.writes.lock().unwrap(), [config]);
        let state = PLUGIN.command(&host, "loot_filter_get", json!({ "buildLoaded": false })).unwrap();
        let currency = state["groups"].as_array().unwrap().iter().find(|g| g["type"] == "currency" && g["tier"] == "s").unwrap();
        assert!(currency["base_types"].as_array().unwrap().len() > 5);
        assert_eq!(currency["look"]["sound"]["id"], 2);
        assert!(state["detected"]["class"].is_null());
        assert_eq!(*host.calls.lock().unwrap(), ["changed", "download"]);
        assert!(PLUGIN.command(&host, "loot_filter_class", json!({ "class": "Ranger" })).unwrap()["weapons"].as_array().unwrap().contains(&json!("bows")));
        assert!(PLUGIN.command(&host, "loot_filter_class", json!({ "class": "Unknown" })).is_err());
        assert!(PLUGIN.command(&host, "loot_filter_set", Value::Null).is_err());
        assert!(PLUGIN.command(&host, "loot_filter_get", json!({ "buildLoaded": "false" })).is_err());
        assert!(PLUGIN.command(&host, "unknown", Value::Null).is_err());
    }

    #[test]
    fn tools_keep_their_schemas_compact_reads_and_change_flags() {
        let host = TestHost::new();
        let defs = PLUGIN.tools(Game::Poe2);
        assert_eq!(defs.iter().map(|t| t.name).collect::<Vec<_>>(), ["get_loot_filter", "set_loot_filter", "save_loot_filter", "test_loot_filter_item"]);
        assert!(defs.iter().all(|t| t.assistant));
        assert!(defs[0].read_only && defs[0].open_world && !defs[0].idempotent);
        assert!(defs[1..3].iter().all(|t| !t.read_only && t.idempotent));
        assert!(defs[3].read_only && !defs[3].open_world);
        assert_eq!(defs[1].schema["properties"]["strictness"]["maximum"], 6);
        assert_eq!(defs[1].schema["$defs"]["rule"]["required"], json!(["name", "action"]));
        let read = PLUGIN.call_tool(&host, "get_loot_filter", Map::new()).unwrap_or_else(|_| panic!("read failed"));
        assert!(!read.changed && read.value.get("previews").is_none());
        assert!(read.value["groups"].as_array().unwrap().iter().all(|g| g["base_types"].as_array().unwrap().len() <= 5));
        let patch = json!({ "strictness": 3 }).as_object().unwrap().clone();
        let out = PLUGIN.call_tool(&host, "set_loot_filter", patch).unwrap_or_else(|_| panic!("update failed"));
        assert!(out.changed);
        assert_eq!(out.value["strictness"], 3);
        let args = json!({ "path": 42 }).as_object().unwrap().clone();
        assert!(matches!(PLUGIN.call_tool(&host, "save_loot_filter", args), Err(ToolError::Invalid(_))));
        let args = json!({ "strictness": 7 }).as_object().unwrap().clone();
        assert!(matches!(PLUGIN.call_tool(&host, "set_loot_filter", args), Err(ToolError::Invalid(_))));
        assert!(matches!(PLUGIN.call_tool(&host, "unknown", Map::new()), Err(ToolError::Failed(_))));
    }

    #[test]
    fn saving_uses_atomic_writes_and_keeps_the_license_and_credit() {
        let host = TestHost::new();
        let folder = host.root.join("game");
        std::fs::create_dir_all(&folder).unwrap();
        let patch = json!({ "folder": folder, "file_name": "My filter.filter", "rules": [highlight_rule()] });
        PLUGIN.command(&host, "loot_filter_set", json!({ "patch": patch })).unwrap();
        let path = PLUGIN.command(&host, "loot_filter_save", json!({ "path": null })).unwrap();
        assert_eq!(path, json!(folder.join("My filter.filter")));
        let text = std::fs::read_to_string(path.as_str().unwrap()).unwrap();
        assert!(text.contains("# NeverSink's filter (MIT)"));
        assert!(text.contains("# Customised with PoB Redux (https://pobredux.com)"));
        assert!(text.contains(&format!("# Source: {SOURCE_COMMIT}")));
        for line in include_str!("LICENSE").lines() {
            assert!(text.contains(&format!("# {line}\n")));
        }
        assert!(text.contains("Show # PoB Redux: My items"));
        assert_eq!(host.writes.lock().unwrap().last().unwrap(), &folder.join("My filter.filter"));
        let target = folder.join("another.filter");
        let args = json!({ "path": target }).as_object().unwrap().clone();
        let out = PLUGIN.call_tool(&host, "save_loot_filter", args).unwrap_or_else(|_| panic!("save failed"));
        assert!(out.changed);
        assert_eq!(out.value["path"], json!(target));
    }

    #[test]
    fn save_rejects_online_filters_symlinks_and_invalid_paths_before_downloading() {
        let host = TestHost::new();
        let online = host.root.join("oNlInEfIlTeRs");
        std::fs::create_dir_all(&online).unwrap();
        for path in [online.join("a.filter"), PathBuf::from("relative.filter"), host.root.join("a.txt")] {
            assert!(PLUGIN.command(&host, "loot_filter_save", json!({ "path": path })).is_err());
        }
        #[cfg(unix)]
        {
            let link = host.root.join("link.filter");
            std::os::unix::fs::symlink(host.root.join("absent.filter"), &link).unwrap();
            assert!(PLUGIN.command(&host, "loot_filter_save", json!({ "path": link })).is_err());
            let alias = host.root.join("alias");
            std::os::unix::fs::symlink(online, &alias).unwrap();
            assert!(PLUGIN.command(&host, "loot_filter_save", json!({ "path": alias.join("a.filter") })).is_err());
        }
        assert!(host.calls.lock().unwrap().is_empty());
        assert!(host.writes.lock().unwrap().is_empty());
    }

    #[test]
    fn failed_writes_leave_settings_unchanged_and_emit_nothing() {
        let mut host = TestHost::new();
        PLUGIN.command(&host, "loot_filter_set", json!({ "patch": { "strictness": 3 } })).unwrap();
        host.fail_write = true;
        host.calls.lock().unwrap().clear();
        assert!(PLUGIN.command(&host, "loot_filter_set", json!({ "patch": { "strictness": 4 } })).unwrap_err().contains("write failed"));
        assert_eq!(load(&host).unwrap().strictness, 3);
        assert!(host.calls.lock().unwrap().is_empty());
    }

    #[test]
    fn every_plugin_surface_is_poe2_only() {
        let mut host = TestHost::new();
        host.game = Game::Poe1;
        assert_eq!(PLUGIN.games(), [Game::Poe2]);
        assert!(PLUGIN.tools(Game::Poe1).is_empty());
        assert!(PLUGIN.topics(Game::Poe1).is_empty());
        assert!(PLUGIN.guide(Game::Poe1).is_none());
        assert!(PLUGIN.instructions(Game::Poe1).is_none());
        for name in ["loot_filter_get", "loot_filter_set", "loot_filter_save", "loot_filter_class", "loot_filter_test"] {
            assert!(PLUGIN.command(&host, name, Value::Null).unwrap_err().contains("Path of Exile 2"));
        }
        for name in ["get_loot_filter", "set_loot_filter", "save_loot_filter", "test_loot_filter_item"] {
            assert!(matches!(PLUGIN.call_tool(&host, name, Map::new()), Err(ToolError::Failed(_))));
        }
        assert_eq!(PLUGIN.topics(Game::Poe2)[0].slug, "loot-filters");
        assert!(PLUGIN.topics(Game::Poe2)[0].text.contains("OnlineFilters"));
        assert!(PLUGIN.guide(Game::Poe2).unwrap().contains("Settings > Plugins"));
        assert!(PLUGIN.instructions(Game::Poe2).unwrap().contains("save_loot_filter"));
    }

    const ROARING_STAFF: &str = "Item Class: Staves\nRarity: Rare\nRoaring Staff\n--------\nRequires: 87 Intelligence\n--------\nItem Level: 66\n--------\nGrants Skill: Level 14 Unleash\n--------\nUnidentified\n";

    #[test]
    fn endgame_hide_rare_bases_ssf_and_item_simulator() {
        let base = test_item(SAMPLE, ROARING_STAFF, None);
        assert!(base.matched);
        assert_eq!(base.action, "Show");
        assert_eq!(base.group, "rr");
        assert_eq!(base.tier, "t2_other");
        assert_eq!(base.section, "endgame_rares");

        // 1. Hide Staves via endgame_hide
        let hide_staves = patch_settings(Settings::default(), json!({
            "endgame_hide": { "rare_weapons": ["Staves"], "rare_armours": ["ar"] }
        })).unwrap();
        let out = apply(SAMPLE, &hide_staves);
        assert!(out.contains("Hide # $type->endgame->conditionalhiders->rare $tier->hideweaponsbytype"));
        assert!(out.contains("Class == \"Staves\""));
        assert!(out.contains("Hide # $type->endgame->conditionalhiders->rare $tier->arhider"));
        let res = test_item(&out, ROARING_STAFF, None);
        assert!(res.matched);
        assert_eq!(res.action, "Hide");
        assert_eq!(res.group, "endgame->conditionalhiders->rare");

        // 2. Hide Roaring Staff and promote Ruby Ring via rare_bases
        let base_override = patch_settings(Settings::default(), json!({
            "rare_bases": { "Roaring Staff": "hide", "Ruby Ring": "a" }
        })).unwrap();
        let out = apply(SAMPLE, &base_override);
        let res = test_item(&out, ROARING_STAFF, None);
        assert!(!res.matched);
        let catalog = rare_catalog(SAMPLE, &base_override);
        let staff = catalog.iter().find(|e| e.name == "Roaring Staff").unwrap();
        assert_eq!(staff.default_rank, "b");
        assert_eq!(staff.rank, "hide");
        assert!(staff.changed);
        let ring = catalog.iter().find(|e| e.name == "Ruby Ring").unwrap();
        assert_eq!(ring.kind, "jewellery");
        assert_eq!(ring.rank, "a");

        // 3. Endgame presets (Monk prioritizing quarterstaves + eves)
        let mut monk = class_fit("Monk");
        monk.enabled = true;
        let endgame_settings = Settings {
            build_fit: monk,
            endgame_fit: EndgameFit {
                enabled: true,
                prioritize_selected: true,
                highlight_weapons: true,
                show_any_t4_t5: false,
                show_best_other_classes: false,
                hide_crafting_below_82: false,
                only_best_basetypes: false,
                hide_untiered_rares: false,
                hide_untiered_magics: false,
            },
            ..Settings::default()
        };
        let out = apply(SAMPLE, &endgame_settings);
        assert!(out.contains("Show # PoB Redux: Highlight build weapons"));
        assert!(out.contains("Hide # %D4 $type->ut->rare $tier->anyremaining4gear"));
        let res = test_item(&out, ROARING_STAFF, None);
        assert_eq!(res.action, "Hide");

        // 4. SSF mode keeps crafting currency, runes, and salvageables visible and can hide chancing bases
        let ssf_settings = patch_settings(Settings::default(), json!({
            "ssf": { "enabled": true, "keep_crafting_currency": true, "keep_runes": true, "keep_salvageable": true, "keep_league_mats": true, "hide_chancing_bases": true }
        })).unwrap();
        let with_chancing = format!("{SAMPLE}\nShow # $type->chancing $tier->chancea\n\tRarity Normal\n\tBaseType == \"Stellar Amulet\"\n");
        let out = apply(&with_chancing, &ssf_settings);
        assert!(out.contains("Show # %H3 $type->currency $tier->e"));
        assert!(out.contains("Show # %H3 $type->sockets->general $tier->supplylow"));
        assert!(out.contains("Show # %D4 $type->endgame->salvagable $tier->quality2armorany"));
        assert!(out.contains("Hide # $type->chancing $tier->chancea"));

        // 5. Changes summary and reset_patch round-trip
        let combined = patch_settings(hide_staves, json!({
            "rare_bases": { "Roaring Staff": "hide" },
            "ssf": { "enabled": true, "keep_runes": true }
        })).unwrap();
        let summary = summarize_changes(SAMPLE, &combined);
        assert!(summary.iter().any(|c| c.id == "ssf"));
        assert!(summary.iter().any(|c| c.id == "endgame_hide_rare_weapons"));
        assert!(summary.iter().any(|c| c.id == "rare_base:Roaring Staff"));
        let mut reset = combined;
        for entry in summary {
            reset = patch_settings(reset, entry.reset_patch).unwrap();
        }
        assert!(summarize_changes(SAMPLE, &reset).is_empty());
    }

    #[test]
    fn simulator_rejects_twice_corrupted_and_explains_matched_conditions() {
        let boots = "Item Class: Boots\nRarity: Magic\nTotemic Greaves of the Thunderhead\n--------\nArmour: 230\n--------\nRequires: Level 61, 81 (unmet) Str\n--------\nItem Level: 66\n--------\n+25% to Lightning Resistance\n";
        let filter = "Show # $type->exotic->state $tier->twicecorruptedmagic\n\tTwiceCorrupted True\n\tRarity Magic\n\tSetFontSize 42\n\nHide # $type->hidelayer $tier->magic\n\tRarity Magic\n\tAreaLevel >= 65\n\tSetFontSize 18\n";
        let res = test_item(filter, boots, None);
        assert!(res.matched);
        assert_eq!(res.action, "Hide");
        assert_eq!(res.group, "hidelayer");
        assert_eq!(res.tier, "magic");
        assert!(res.parsed.identified);
        assert!(!res.parsed.twice_corrupted);
        assert!(res.conditions.iter().any(|c| c == "Rarity Magic"));
        assert!(res.conditions.iter().any(|c| c == "AreaLevel >= 65"));

        let bad_shield = patch_settings(Settings::default(), json!({
            "rules": { "add": [{ "name": "Bad shield", "action": "hide", "classes": ["Shields"] }] }
        }));
        let err = bad_shield.unwrap_err();
        assert!(err.contains("Unknown PoE2 Class \"Shields\""));
        assert!(err.contains("\"Tower Shields\"") && err.contains("\"Targes\"") && err.contains("\"Crest Shields\""));
    }
}
