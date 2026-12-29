use regex::Regex;
use std::sync::LazyLock;

static GET_SERVICE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?i)[:.](?:GetService|FindService|WaitForChild|FindFirstChild)\(\s*["']([^"']+)["']\s*\)"#)
        .unwrap()
});
static BRACKET: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"\[\s*["']([^"']+)["']\s*\]"#).unwrap());

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstancePath(Vec<String>);

impl InstancePath {
    pub fn parse(text: &str) -> Self {
        let text = GET_SERVICE.replace_all(text, ".$1");
        let text = BRACKET.replace_all(&text, ".$1");
        let mut parts: Vec<String> = text
            .split(['.', '/', '\\'])
            .map(|part| part.trim().to_lowercase())
            .filter(|part| !part.is_empty())
            .collect();
        if parts.first().is_some_and(|part| part == "game") {
            parts.remove(0);
        }
        Self(parts)
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn contains(&self, other: &Self) -> bool {
        !self.is_empty() && other.0.starts_with(&self.0)
    }

    pub fn is_tail_of(&self, other: &Self) -> bool {
        !self.is_empty() && other.0.ends_with(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spellings_of_one_script_are_equal() {
        let expected = InstancePath::parse("ServerScriptService.ShopServer");
        for text in [
            "game.ServerScriptService.ShopServer",
            " Game.serverscriptservice.shopserver ",
            "ServerScriptService/ShopServer",
            r#"game:GetService("ServerScriptService").ShopServer"#,
            r#"game.ServerScriptService["ShopServer"]"#,
        ] {
            assert_eq!(InstancePath::parse(text), expected, "{text}");
        }
    }

    #[test]
    fn a_folder_contains_children_but_not_lookalikes() {
        let shop = InstancePath::parse("StarterGui.Shop");
        assert!(shop.contains(&InstancePath::parse("game.StarterGui.Shop.Window")));
        assert!(!shop.contains(&InstancePath::parse("game.StarterGui.ShopSign")));
    }
}
