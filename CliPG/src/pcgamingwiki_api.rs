use std::ffi::OsString;
use urlencoding::encode;
use crate::pg_api::{PartidaGuardadaContingutAPI, RTYPE};

const USER_BOT: &str = "Bcedu@SincroPG";
const PASSWORD_BOT: &str = "bgrl4snrn8o5676e8t1hue1c8cd6fggu";
const PC_GAMING_WIKI_BASE_URL: &str = "https://www.pcgamingwiki.com/w/api.php?";
const PC_GAMING_WIKI_LOGIN_STEP_1: &str = "action=query&meta=tokens&type=login&format=json";
pub struct PcGamingWikiApi {
    client: reqwest::blocking::Client,
    user: String,
    password: String,
}
impl PcGamingWikiApi {
    pub fn new() -> Self {
        PcGamingWikiApi {
            client: reqwest::blocking::Client::builder().cookie_store(true).build().unwrap(),
            user: USER_BOT.clone().to_string(),
            password: PASSWORD_BOT.clone().to_string(),
        }
    }
    pub fn with_user_and_password(mut self, user: &str, password: &str) -> Self {
        self.user = user.to_string();
        self.password = password.to_string();
        self
    }
    fn make_request_inner(&self, rtype: RTYPE, request_url: &str, body: Option<&[(&str, &str)]>) -> serde_json::Value {
        println!("REQUEST {:?} {request_url}", rtype);
        let response = match rtype {
            RTYPE::GET => match body {
                Some(body) => self.client.get(request_url).query(body).send(),
                None => self.client.get(request_url).send(),
            },
            RTYPE::POST => match body {
                Some(body) => self.client.post(request_url).form(body).send(),
                None => self.client.post(request_url).send(),
            },
            RTYPE::DELETE => self.client.delete(request_url).send(),
        };
        //println!("RESPONSE:\n{:?}\n---------------------------------\n", response);
        match response {
            Ok(response) => match response.error_for_status() {
                Ok(response) => match response.json::<serde_json::Value>() {
                    Ok(json) => json,
                    Err(_) => serde_json::json!({}),
                },
                Err(_) => serde_json::json!({}),
            },
            Err(_) => serde_json::json!({}),
        }
    }
    pub fn login(&self) -> bool {
        let step_1_request = format!("{PC_GAMING_WIKI_BASE_URL}{PC_GAMING_WIKI_LOGIN_STEP_1}");
        let step_1_json: serde_json::Value = self.make_request_inner(RTYPE::GET, step_1_request.as_str(), None);
        let login_token = match step_1_json["query"]["tokens"]["logintoken"].as_str() {
            Some(token) => token,
            None => return false,
        };
        // Step 2: obtenir credencials per el bot
        let step_2_request = format!("{PC_GAMING_WIKI_BASE_URL}");
        let step2_body = [
            ("action", "login"),
            ("lgname", self.user.as_str()),
            ("lgpassword", self.password.as_str()),
            ("lgtoken", login_token),
            ("format", "json"),
        ];
        let step_2_json: serde_json::Value = self.make_request_inner(RTYPE::POST, step_2_request.as_str(), Some(step2_body.as_slice()));
        let login_result = match step_2_json["login"]["result"].as_str() {
            Some(aux) => aux,
            None => return false,
        };
        login_result == "Success"
    }
    pub fn buscar_videojoc(&self, videojoc_a_buscar: &str) -> Vec<String> {
        if !self.login() {
            return Vec::new();
        }
        let search_params = &[
            ("action", "opensearch"),
            ("search", videojoc_a_buscar),
            ("redirects", "resolve"),
            ("format", "json"),
        ];
        let json = self.make_request_inner(RTYPE::GET, PC_GAMING_WIKI_BASE_URL, Some(search_params));
        let results = match json[1].as_array() {
            Some(results) => results,
            None => return Vec::new(),
        };
        results
            .iter()
            .filter_map(|game| game.as_str().map(String::from))
            .collect()
    }
    pub fn get_videojoc_id_desde_nom(&self, videojoc: &str) -> Option<String> {
        if !self.login() {
            return None;
        }
        let where_clause = format!("Game._pageName=\"{videojoc}\"");
        let search_params = &[
            ("action", "cargoquery"),
            ("fields", "Game._pageID=PageID"),
            ("tables", "Game"),
            ("where", where_clause.as_str()),
            ("format", "json"),
        ];
        self.inner_get_videojoc_id(search_params)
    }
    pub fn get_videojoc_id_desde_steam_id(&self, steam_id: &str) -> Option<String> {
        if !self.login() {
            return None;
        }
        let where_clause = format!("Game.Steam_AppID HOLDS \"{steam_id}\"");
        let search_params = &[
            ("action", "cargoquery"),
            ("fields", "Game._pageID=PageID"),
            ("tables", "Game"),
            ("where", where_clause.as_str()),
            ("format", "json"),
        ];
        self.inner_get_videojoc_id(search_params)
    }
    fn inner_get_videojoc_id(&self, search_params: &[(&str, &str)]) -> Option<String> {
        let json_response = self.make_request_inner(RTYPE::GET, PC_GAMING_WIKI_BASE_URL, Some(search_params));
        let res_list = match json_response["cargoquery"].as_array() {
            Some(aux) => aux,
            None => return None,
        };
        match res_list.first() {
            Some(game) => game["title"]["PageID"].as_str().map(String::from),
            None => None,
        }
    }
    pub fn get_partides_guardades_path(&self, videojoc_id: &str) -> Vec<(String, String)> {
        if !self.login() {
            return Vec::new();
        }
        let where_clause = format!("GameData._pageID=\"{videojoc_id}\"");
        let search_params = &[
            ("action", "cargoquery"),
            ("tables", "GameData"),
            ("fields", "GameData.Paths, GameData.Type, GameData.Platform"),
            ("where", where_clause.as_str()),
            ("format", "json"),
        ];
        let json_response = self.make_request_inner(RTYPE::GET, PC_GAMING_WIKI_BASE_URL, Some(search_params));
        let res_list = match json_response["cargoquery"].as_array() {
            Some(aux) => aux,
            None => return Vec::new(),
        };
        println!("{:?}", res_list);
        let mut paths = Vec::new();
        for aux in res_list {
            if aux["title"]["Type"].as_str().unwrap_or("") == "Saves" {
                let new_path = aux["title"]["Paths"].as_str().unwrap_or("").to_string();
                let new_platform = aux["title"]["Platform"].as_str().unwrap_or("").to_string();
                if (new_path != "") {
                    paths.push((new_platform, new_path));
                }
            }
        }
        paths
    }
}

#[cfg(test)]
pub mod tests {
    use crate::pcgamingwiki_api::PcGamingWikiApi;

    #[test]
    fn test_login() {
        // Si tot esta be funciona
        let check = PcGamingWikiApi::new().login();
        assert!(check);
    }
    #[test]
    fn test_login_fails_doesnt_panic() {
        // Si tot esta be funciona
        let check = PcGamingWikiApi::new().with_user_and_password("pastanaga", "bullida").login();
        assert!(!check);
    }
    #[test]
    fn test_buscar_videojoc() {
        let check = PcGamingWikiApi::new().buscar_videojoc("Elden Ring");
        assert_eq!(check.len(), 2);
        assert_eq!(check[0], "Elden Ring");
        assert_eq!(check[1], "Elden Ring Nightreign");
    }
    #[test]
    fn test_buscar_videojoc_fail() {
        let check = PcGamingWikiApi::new().buscar_videojoc("PASTANAGABULLIDA");
        assert_eq!(check.len(), 0);
    }
    #[test]
    fn test_get_videojoc_id_desde_nom() {
        let check = PcGamingWikiApi::new().get_videojoc_id_desde_nom("Napoleon: Total War");
        assert_eq!(check.unwrap(), "4456");
    }
    #[test]
    fn test_get_videojoc_id_desde_nom_fails() {
        let check = PcGamingWikiApi::new().get_videojoc_id_desde_nom("PASTANAGABULLIDA");
        assert!(check.is_none());
    }
    #[test]
    fn test_get_videojoc_id_desde_steam_id() {
        let check = PcGamingWikiApi::new().get_videojoc_id_desde_steam_id("34030");
        assert_eq!(check.unwrap(), "4456");
    }
    #[test]
    fn test_get_videojoc_id_desde_steam_id_fails() {
        let check = PcGamingWikiApi::new().get_videojoc_id_desde_steam_id("PASTANAGABULLIDA");
        assert!(check.is_none());
    }
    #[test]
    fn test_get_partides_guardades_path() {
        let check = PcGamingWikiApi::new().get_partides_guardades_path("4456");
        assert_eq!(check.len(), 1);
        assert_eq!(check[0].0, "Windows");
        assert_eq!(check[0].1, "%APPDATA%\\The Creative Assembly\\Napoleon\\save_games\\");
    }
    #[test]
    fn test_get_partides_guardades_path_fails() {
        let check = PcGamingWikiApi::new().get_partides_guardades_path("PASTANAGABULLIDA");
        assert_eq!(check.len(), 0);
    }
}