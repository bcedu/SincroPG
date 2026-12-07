use crate::videojoc::Videojoc;
use crate::videojoc::partida_guardada::PartidaGuardada;
use serde::{Deserialize, Serialize};
use urlencoding::encode;

pub trait PartidesGuardadesAPI {
    fn probar_connexio(&self) -> bool;
    // GET /api/v1/test
    fn get_espai_lliure(&self) -> String;
    // GET /api/v1/stats
    fn get_videojocs(&self) -> Vec<(String,String)>;
    // GET /api/v1/videojocs
    fn delete_videojoc(&self, videojoc: String);
    // DELETE /api/v1/videojocs/{videojoc_id}
    fn get_partides_guardades(&self, videojoc: &Videojoc) -> Vec<PartidaGuardada>;
    // GET /api/v1/videojocs/{videojoc_id}/partides
    fn post_partida_guardada(&self, partida_guardada: &PartidaGuardada) -> Result<(), String>;
    // POST /api/v1/videojocs/{videojoc_id}/partides
    fn get_partida_guardada(&self, partida_guardada: &PartidaGuardada) -> Vec<u8>;
    // GET /api/v1/videojocs/{videojoc_id}/partides/{partida_id}/contingut
    fn delete_partida_guardada(&self, partida_guardada: &PartidaGuardada);
    // DELETE /api/v1/videojocs/{videojoc_id}/partides/{partida_id}
}

pub struct PgAPI {
    pub url: String,
    usuari: String,
    contrassenya: String,
    client: reqwest::blocking::Client,
}
#[derive(Debug, Serialize, Deserialize)]
struct ServerStats {
    free_space: String,
}
#[derive(Debug, Deserialize)]
struct VideojocAPI {
    id: String,
    nom: String,
    mida: Option<String>,
}
#[derive(Debug, Deserialize)]
struct PartidaGuardadaAPI {
    nom: String,
    hash: String,
}
#[derive(Debug, Deserialize, Serialize)]
pub struct PartidaGuardadaContingutAPI {
    nom: String,
    contingut: Vec<u8>,
}
#[derive(Debug)]
pub enum RTYPE {
    GET,
    POST,
    DELETE,
}

impl PgAPI {
    pub fn new(url: String, usuari: String, contrassenya: String) -> Self {
        PgAPI {
            url,
            usuari,
            contrassenya,
            client: reqwest::blocking::Client::new(),
        }
    }
    fn make_get_request(&self, endpoint: &str) -> reqwest::blocking::Response {
        self.make_request(RTYPE::GET, endpoint, None)
    }
    fn make_post_request(&self, endpoint: &str, body: PartidaGuardadaContingutAPI) -> reqwest::blocking::Response {
        self.make_request(RTYPE::POST, endpoint, Some(body))
    }
    fn make_delete_request(&self, endpoint: &str) -> reqwest::blocking::Response {
        self.make_request(RTYPE::DELETE, endpoint, None)
    }
    fn make_request(&self, rtype: RTYPE, endpoint: &str, body: Option<PartidaGuardadaContingutAPI>) -> reqwest::blocking::Response {
        self.make_request_inner(rtype, endpoint, body).unwrap_or_else(|e| panic!("Error en la petició: {}", e))
    }
    fn make_request_inner(&self, rtype: RTYPE, endpoint: &str, body: Option<PartidaGuardadaContingutAPI>) -> Result<reqwest::blocking::Response, reqwest::Error> {
        let mut request_url = format!("{url}/api/v1", url = self.url.clone());
        for endpoint_part in endpoint.split('/') {
            request_url = format!("{}/{}", request_url, encode(endpoint_part));
        }
        println!("REQUEST {:?} {request_url}", rtype);
        let response;
        match rtype {
            RTYPE::GET => {
                response = self.client.get(request_url).basic_auth(self.usuari.clone(), Some(self.contrassenya.clone())).send();
            }
            RTYPE::POST => match body {
                Some(body) => {
                    response = self.client.post(request_url).basic_auth(self.usuari.clone(), Some(self.contrassenya.clone())).json(&body).send();
                }
                None => {
                    response = self.client.post(request_url).basic_auth(self.usuari.clone(), Some(self.contrassenya.clone())).send();
                }
            },
            RTYPE::DELETE => {
                response = self.client.delete(request_url).basic_auth(self.usuari.clone(), Some(self.contrassenya.clone())).send();
            }
        }
        response
    }
    pub fn _post_partida_guardada(&self, partida_guardada: &PartidaGuardada) -> PartidaGuardadaContingutAPI {
        if partida_guardada.videojoc.is_empty() {
            panic!("No es pot pujar la partida {} si no te el videojoc definit.", partida_guardada.nom.to_str().unwrap());
        }
        let content = partida_guardada.read_file_sync();
        let pa = PartidaGuardadaContingutAPI {
            nom: partida_guardada.nom.to_str().unwrap().to_string(),
            contingut: content,
        };
        pa
    }
    pub fn _get_partida_guardada(&self, partida_guardada: &PartidaGuardada) -> String {
        // GET /api/v1/videojocs/{videojoc_id}/partides/{partida_id}/contingut
        if partida_guardada.videojoc.is_empty() {
            panic!("No es pot descarregar la partida {} si no te el videojoc definit.", partida_guardada.nom.to_str().unwrap());
        }
        let request_url = format!("videojocs/{}/partides/{}/contingut", partida_guardada.videojoc, partida_guardada.nom.to_str().unwrap());
        request_url
    }
}

impl PartidesGuardadesAPI for PgAPI {
    fn probar_connexio(&self) -> bool {
        match self.make_request_inner(RTYPE::GET, "test", None) {
            Ok(resp) => resp.status().is_success(),
            Err(_) => false,
        }
    }
    fn get_espai_lliure(&self) -> String {
        // GET /api/v1/videojocs
        let response = self.make_get_request("stats");
        let stats: ServerStats = response.json().unwrap_or(
          ServerStats {
              free_space: "- MB".to_string()
          }
        );
        stats.free_space
    }
    fn get_videojocs(&self) -> Vec<(String,String)> {
        // GET /api/v1/videojocs
        let mut videojocs = Vec::new();
        let response = self.make_get_request("videojocs");
        let videojocs_server: Vec<VideojocAPI> = response.json().unwrap();
        for v in videojocs_server {
            videojocs.push((v.nom, format!("{} MB", v.mida.unwrap_or("-".to_string()))));
        }
        videojocs
    }
    fn delete_videojoc(&self, videojoc: String) {
        // DELETE /api/v1/videojoc/{videojoc_id}
        let request_url = format!("videojocs/{videojoc}");
        self.make_delete_request(request_url.as_str());
    }
    fn get_partides_guardades(&self, videojoc: &Videojoc) -> Vec<PartidaGuardada> {
        // GET /api/v1/videojocs/{videojoc_id}/partides
        let v = Videojoc::from(videojoc);
        let nom_videojoc = v.nom.to_string_lossy().to_string();
        let mut partides = Vec::new();
        let request_url = format!("videojocs/{nom_videojoc}/partides");
        let response = self.make_get_request(request_url.as_str());
        let partides_server: Vec<PartidaGuardadaAPI> = response.json().unwrap();
        for p in partides_server {
            let path = format!("{}/{}", v.local_folder.to_str().unwrap().to_string(), p.nom);
            let pg = PartidaGuardada::new(path).with_hash(p.hash).with_videojoc(&v);
            partides.push(pg);
        }
        partides
    }
    fn post_partida_guardada(&self, partida_guardada: &PartidaGuardada) -> Result<(), String> {
        // POST /api/v1/videojocs/{videojoc_id}/partides
        let pa = self._post_partida_guardada(partida_guardada);
        let request_url = format!("videojocs/{}/partides", partida_guardada.videojoc);
        let response = self.make_post_request(request_url.as_str(), pa);
        if response.status().is_success() {
            Ok(())
        } else {
            let status = response.status();
            let body = response.text().unwrap_or_default();
            Err(format!("Error al sincronitzar {}: {}", status, body))
        }
    }
    fn get_partida_guardada(&self, partida_guardada: &PartidaGuardada) -> Vec<u8> {
        // GET /api/v1/videojocs/{videojoc_id}/partides/{partida_id}/contingut
        let request_url = self._get_partida_guardada(partida_guardada);
        let pg: PartidaGuardadaContingutAPI = self.make_get_request(request_url.as_str()).json().unwrap();
        pg.contingut
    }
    fn delete_partida_guardada(&self, partida_guardada: &PartidaGuardada) {
        // DELETE /api/v1/videojocs/{videojoc_id}/partides/{partida_id}
        let request_url = format!("videojocs/{}/partides/{}", partida_guardada.videojoc, partida_guardada.nom.to_str().unwrap());
        self.make_delete_request(request_url.as_str());
    }
}

#[cfg(test)]
pub mod tests {
    use crate::pg_api::{PartidesGuardadesAPI, PgAPI};
    use crate::videojoc::Videojoc;
    use crate::videojoc::partida_guardada::PartidaGuardada;
    use mockito::{Mock, Server};
    use std::path::PathBuf;
    use urlencoding::encode;
    fn get_pg_api(url: String) -> PgAPI {
        PgAPI::new(url, String::from("admin"), String::from("pastanagabullida"))
    }
    fn get_fake_server(url: &str) -> (mockito::ServerGuard, Mock) {
        let mut server = Server::new();
        let mut encoded = format!("/api/v1");
        for endpoint_part in url.split('/') {
            encoded = format!("{}/{}", encoded, encode(endpoint_part));
        }
        let _mock = server
            .mock("GET", encoded.as_str())
            .match_header("authorization", "Basic YWRtaW46cGFzdGFuYWdhYnVsbGlkYQ==")
            .with_status(200)
            .expect(1);
        (server, _mock)
    }
    fn setup_fake_server_probar_connexio() -> mockito::ServerGuard {
        let (server, _mock) = get_fake_server("test");
        _mock.create();
        server
    }
    fn setup_fake_server_get_videojocs() -> mockito::ServerGuard {
        let (server, _mock) = get_fake_server("videojocs");
        _mock
            .with_header("content-type", "application/json")
            .with_body(
                r#"[
            { "id": "m", "nom": "Mount & blade Warband 2", "mida": "0"},
            { "id": "n", "nom": "Napoleón TW HD", "mida": "0" },
            { "id": "t", "nom": "Total War 40k", "mida": "Desconegut" }
        ]"#,
            )
            .create();
        server
    }
    fn setup_fake_server_get_partides_guardades(nom_videojoc: String) -> mockito::ServerGuard {
        let (server, _mock) = get_fake_server(format!("videojocs/{nom_videojoc}/partides").as_str());
        _mock
            .with_header("content-type", "application/json")
            .with_body(
                r#"[
            { "nom": "save1.txt", "hash": "patata" },
            { "nom": "save", "hash": "pastanaga" },
            { "nom": "1234@.xml,1", "hash": "@@" }
        ]"#,
            )
            .create();
        server
    }
    fn setup_fake_server_post_partida_guardada(nom_videojoc: String) -> (mockito::ServerGuard, Mock) {
        let url = format!("videojocs/{nom_videojoc}/partides");
        let mut server = Server::new();
        let mut encoded = format!("/api/v1");
        for endpoint_part in url.split('/') {
            encoded = format!("{}/{}", encoded, encode(endpoint_part));
        }
        let contingut_bytes = "Soc una partida guardada del Napoleón".as_bytes().to_vec();
        let contingut_str = contingut_bytes.iter().map(|b| b.to_string()).collect::<Vec<_>>().join(",");
        let expected_body = format!(r#"{{"nom":"save1.txt","contingut":[{}]}}"#, contingut_str);
        let _mock = server
            .mock("POST", encoded.as_str())
            .match_header("authorization", "Basic YWRtaW46cGFzdGFuYWdhYnVsbGlkYQ==")
            .match_body(expected_body.as_str())
            .with_status(201)
            .expect(1)
            .create();
        (server, _mock)
    }
    fn setup_fake_server_get_partida_guardada(nom_videojoc: String, nom_partida: String) -> mockito::ServerGuard {
        let (server, _mock) = get_fake_server(format!("videojocs/{nom_videojoc}/partides/{nom_partida}/contingut").as_str());
        let contingut_bytes = "Pastanaga Bullida À@".as_bytes().to_vec();
        let contingut_str = contingut_bytes.iter().map(|b| b.to_string()).collect::<Vec<_>>().join(",");
        let expected_body = format!(r#"{{"nom":"save1.txt","contingut":[{}]}}"#, contingut_str);
        _mock.with_header("content-type", "application/json").with_body(expected_body.as_str()).create();
        server
    }
    fn get_partida_path_ntw_s1() -> String {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures_pg_api/path a videojocs/Napoleón TW HD/save1.txt")
            .to_str()
            .unwrap()
            .to_string()
    }
    pub fn get_partida_ntw_s1() -> PartidaGuardada {
        let mut pg = PartidaGuardada::new(get_partida_path_ntw_s1());
        pg.videojoc = "Napoleón TW HD".to_string();
        pg
    }
    #[test]
    fn test_probar_connexio() {
        let server = setup_fake_server_probar_connexio();
        let pgapi = get_pg_api(server.url().clone());
        let check = pgapi.probar_connexio();
        assert!(check);
    }
    #[test]
    fn test_get_videojocs() {
        let server = setup_fake_server_get_videojocs();
        let pgapi = get_pg_api(server.url().clone());
        let videojocs = pgapi.get_videojocs();
        assert_eq!(videojocs.len(), 3);
        assert_eq!(videojocs.get(0).unwrap().0.to_string(), "Mount & blade Warband 2".to_string());
        assert_eq!(videojocs.get(1).unwrap().0.to_string(), "Napoleón TW HD".to_string());
        assert_eq!(videojocs.get(2).unwrap().0.to_string(), "Total War 40k".to_string());
    }
    #[test]
    fn test_get_partides_guardades() {
        let nom_videojoc = "Napoleón TW HD";
        let server = setup_fake_server_get_partides_guardades(nom_videojoc.to_string());
        let pgapi = get_pg_api(server.url().clone());
        let fake_path = format!("patata/{}", nom_videojoc);
        let fake_path_save_1 = format!("patata/{}/save1.txt", nom_videojoc);
        let videojocs = pgapi.get_partides_guardades(&Videojoc::new(fake_path));
        assert_eq!(videojocs.len(), 3);
        assert_eq!(videojocs.get(0).unwrap().nom.to_str().unwrap().to_string(), "save1.txt".to_string());
        assert_eq!(videojocs.get(0).unwrap().hash.to_string(), "patata".to_string());
        assert_eq!(videojocs.get(0).unwrap().videojoc.to_string(), nom_videojoc.to_string());
        assert_eq!(videojocs.get(0).unwrap().path.as_os_str().to_string_lossy().to_string(), fake_path_save_1);
        assert_eq!(videojocs.get(1).unwrap().nom.to_str().unwrap().to_string(), "save".to_string());
        assert_eq!(videojocs.get(1).unwrap().hash.to_string(), "pastanaga".to_string());
        assert_eq!(videojocs.get(1).unwrap().videojoc.to_string(), nom_videojoc.to_string());
        assert_eq!(videojocs.get(2).unwrap().nom.to_str().unwrap().to_string(), "1234@.xml,1".to_string());
        assert_eq!(videojocs.get(2).unwrap().hash.to_string(), "@@".to_string());
        assert_eq!(videojocs.get(2).unwrap().videojoc.to_string(), nom_videojoc.to_string());
    }
    #[test]
    fn test_post_partida_guardada() {
        let nom_videojoc = "Napoleón TW HD";
        let (server, _mock) = setup_fake_server_post_partida_guardada(nom_videojoc.to_string());
        let pgapi = get_pg_api(server.url().clone());
        let partida = get_partida_ntw_s1();
        pgapi.post_partida_guardada(&partida).unwrap();
        _mock.assert();
    }
    #[test]
    fn test_get_partida_guardada() {
        let nom_videojoc = "Napoleón TW HD";
        let partida = get_partida_ntw_s1();
        let server = setup_fake_server_get_partida_guardada(nom_videojoc.to_string(), partida.nom.to_str().unwrap().to_string());
        let pgapi = get_pg_api(server.url().clone());
        let content = pgapi.get_partida_guardada(&partida);
        let expected = "Pastanaga Bullida À@".as_bytes().to_vec();
        assert_eq!(content, expected);
    }
}
