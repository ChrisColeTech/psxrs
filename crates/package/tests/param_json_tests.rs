//! Synthetic `param.json` fixtures (docs/00 §5): the four fields the PS5 probe needs, the
//! localized title through `defaultLanguage`, and the refusals when a field is missing.

use package::formats::param_json;

fn fixture() -> String {
    r#"{
    "titleId": "PPSA38500",
    "contentId": "EP1004-PPSA38500_00-GRANDTHEFTAUTO00",
    "contentVersion": "01.002.001",
    "localizedParameters": {
        "de-DE": {"titleName": "Grand Theft Auto VI"},
        "defaultLanguage": "en-US",
        "en-US": {"titleName": "Grand Theft Auto VI"},
        "fr-FR": {"titleName": "Grand Theft Auto VI"}
    }
}"#
    .to_string()
}

#[test]
fn the_four_fields_parse_with_the_localized_title() {
    let parsed = param_json::parse("param.json", 0, fixture().as_bytes()).expect("parses");
    assert_eq!(parsed.title_id, "PPSA38500");
    assert_eq!(parsed.content_id, "EP1004-PPSA38500_00-GRANDTHEFTAUTO00");
    assert_eq!(parsed.version, "01.002.001");
    assert_eq!(parsed.title, "Grand Theft Auto VI");
}

#[test]
fn the_default_language_picks_its_own_title() {
    let json = fixture().replace(
        "\"en-US\": {\"titleName\": \"Grand Theft Auto VI\"}",
        "\"en-US\": {\"titleName\": \"GTA VI (US)\"}",
    );
    let parsed = param_json::parse("param.json", 0, json.as_bytes()).expect("parses");
    assert_eq!(parsed.title, "GTA VI (US)");
}

#[test]
fn every_missing_field_is_an_error_naming_it() {
    let cases: [(&str, String); 6] = [
        (
            "titleId",
            fixture().replace("\"titleId\": \"PPSA38500\"", "\"titleId\": 7"),
        ),
        (
            "contentId",
            fixture().replace("\"contentId\"", "\"contentIdX\""),
        ),
        (
            "contentVersion",
            fixture().replace(
                "\"contentVersion\": \"01.002.001\"",
                "\"contentVersionX\": \"9\"",
            ),
        ),
        (
            "localizedParameters",
            fixture().replace("\"localizedParameters\"", "\"localizationParameters\""),
        ),
        (
            "defaultLanguage",
            fixture().replace("\"defaultLanguage\"", "\"defaultLang\""),
        ),
        (
            "titleName",
            fixture().replace("{\"titleName\": \"Grand Theft Auto VI\"}", "{}"),
        ),
    ];
    for (name, json) in cases {
        let error = param_json::parse("param.json", 0x1234, json.as_bytes()).expect_err(name);
        assert_eq!(error.field, name, "{name}");
        assert_eq!(error.offset, 0x1234);
    }
}

#[test]
fn user_parameters_are_read_by_number() {
    let json =
        br#"{"userDefinedParam1": 266768, "userDefinedParam2": -1, "userDefinedParam3": "x"}"#;
    assert_eq!(param_json::user_parameter("p", json, 1), Ok(Some(266_768)));
    assert_eq!(param_json::user_parameter("p", json, 2), Ok(Some(u32::MAX)));
    assert_eq!(param_json::user_parameter("p", json, 4), Ok(None));
    let error = param_json::user_parameter("p", json, 3).expect_err("a string");
    assert_eq!(error.field, "userDefinedParam3");
}

#[test]
fn bytes_that_are_not_json_are_refused() {
    let error = param_json::parse("param.json", 0, b"not json at all").expect_err("json");
    assert_eq!(error.field, "JSON");
}
