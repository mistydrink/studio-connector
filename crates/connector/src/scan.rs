use crate::client::StudioClient;
use crate::memory::MapEntry;
use crate::people::Place;
use anyhow::{Context, Result};
use serde_json::json;

const START: &str = "MAP~~";
const END: &str = "~~END";

const CODE: &str = r#"-- studio-connector scan
local services = { "Workspace", "ReplicatedFirst", "ReplicatedStorage", "ServerScriptService", "ServerStorage", "StarterGui", "StarterPack", "StarterPlayer" }
local kinds = { "LuaSourceContainer", "RemoteEvent", "UnreliableRemoteEvent", "RemoteFunction", "BindableEvent", "BindableFunction", "LayerCollector" }
local found = {}
for _, name in services do
	local service = game:GetService(name)
	for _, item in service:GetDescendants() do
		local wanted = item.Parent == service and (item:IsA("Folder") or item:IsA("Model"))
		for _, kind in kinds do
			wanted = wanted or item:IsA(kind)
		end
		if wanted and #found < 1000 then
			table.insert(found, item.ClassName .. "|" .. item:GetFullName())
		end
	end
end
return "MAP~~" .. table.concat(found, "~~") .. "~~END"
"#;

pub const PLACE_CODE: &str = r#"-- studio-connector place
return "PLACE~~" .. string.format("%d", game.PlaceId) .. "~~" .. game.Name .. "~~END""#;

/// The place in Studio's answer to `PLACE_CODE`. A place that was never published has id 0.
pub fn open_place(answer: &str) -> Option<Place> {
    let (_, rest) = answer.split_once("PLACE~~")?;
    let (id, rest) = rest.split_once("~~")?;
    let (name, _) = rest.split_once(END)?;
    Some(Place {
        id: id.parse().ok()?,
        name: name.to_string(),
    })
}

pub fn read_place(studio: &mut StudioClient) -> Result<Place> {
    let answer = studio.call("execute_luau", json!({"code": PLACE_CODE}))?;
    open_place(&answer).with_context(|| format!("Studio didn't say which place is open: {answer}"))
}

pub fn scan(studio: &mut StudioClient) -> Result<Vec<MapEntry>> {
    let answer = studio.call("execute_luau", json!({"code": CODE}))?;
    parse(&answer).with_context(|| format!("Studio gave an answer that is not a map: {answer}"))
}

fn parse(answer: &str) -> Option<Vec<MapEntry>> {
    let (_, rest) = answer.split_once(START)?;
    let (list, _) = rest.split_once(END)?;
    let entries = list.split("~~").filter_map(|entry| {
        let (class, path) = entry.split_once('|')?;
        Some(MapEntry {
            path: path.to_string(),
            class: class.to_string(),
            purpose: String::new(),
        })
    });
    Some(entries.collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_map_inside_other_text() {
        let map = parse("{\"result\":\"MAP~~Script|ServerScriptService.Main~~END\"}").unwrap();
        assert_eq!(map[0].path, "ServerScriptService.Main");
        assert_eq!(map[0].class, "Script");
        assert!(parse("MAP~~~~END").unwrap().is_empty());
        assert!(parse("nil").is_none());
    }
}
