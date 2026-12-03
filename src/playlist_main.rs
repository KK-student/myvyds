use std::{
    collections::{HashMap, HashSet},
    ops::{Deref, DerefMut},
};

use actix_multipart::Multipart;
use actix_web::{HttpResponse, Responder, get, post, web::Query};
use json_escape::escape_str;
use serde::Deserialize;
use serde_json::Value;

use crate::{
    DATA_MANAGER,
    file_handling::saveable::{make_json_list_from_num_list, make_json_list_from_strings},
    user_main::{UserIdQuery, authenticate},
};

#[post("/user/get_playlist_names")]
async fn get_playlist_names(mut payload: Multipart) -> impl Responder {
    let response401 = HttpResponse::Unauthorized().finish();

    //Get and verify user_id and session_id:
    let (_parsed_form_data, user_id) = match authenticate(&mut payload).await {
        Some(data) => data,
        None => return response401,
    };

    //Get DATA_MANAGER:
    let data_manager_mutg = DATA_MANAGER.lock().unwrap();
    let data_manager = data_manager_mutg.deref();

    let playlist_names: Vec<String> = match data_manager.get_playlist_names(&user_id) {
        Some(res) => res,
        None => return HttpResponse::NotFound().finish(),
    };
    let mut public_playlist_names: Vec<String> = Vec::new();
    let mut private_playlist_names: Vec<String> = Vec::new();
    for playlist_name in playlist_names {
        if data_manager
            .playlist_get_publicity(&user_id, playlist_name.as_str())
            .unwrap()
            .unwrap()
        {
            public_playlist_names.push(playlist_name);
        } else {
            private_playlist_names.push(playlist_name);
        }
    }

    HttpResponse::Ok().body(format!(
        "{{\"public_playlist_names\": {}, \"private_playlist_names\": {}}}",
        make_json_list_from_strings(&public_playlist_names),
        make_json_list_from_strings(&private_playlist_names)
    ))
}

#[get("/user/get_public_playlist_names")]
#[allow(clippy::blocks_in_conditions)]
async fn get_public_playlist_names(q: Query<UserIdQuery>) -> impl Responder {
    let public_playlist_names: Vec<String> = match {
        let data_manager_mutg = DATA_MANAGER.lock().unwrap();
        let data_manager = data_manager_mutg.deref();
        data_manager.get_public_playlist_names(&q.user_id)
    } {
        Some(res) => res,
        None => return HttpResponse::NotFound().finish(),
    };

    HttpResponse::Ok().body(format!(
        "{{\"public_playlist_names\": {}}}",
        make_json_list_from_strings(&public_playlist_names)
    ))
}

fn get_options(parsed_form_data: &HashMap<String, Vec<u8>>) -> Option<Value> {
    let options_json_bytes: &Vec<u8> = parsed_form_data.get("options")?;
    let options_json_string = match str::from_utf8(options_json_bytes.as_slice()) {
        Ok(val) => val,
        Err(_) => return None,
    };
    serde_json::from_str::<Value>(options_json_string).ok()
}

#[post("/user/add_playlist")]
async fn add_playlist(mut payload: Multipart) -> impl Responder {
    let response401 = HttpResponse::Unauthorized().finish();
    let response400 = HttpResponse::BadRequest().finish();
    let response409 = HttpResponse::Conflict().finish();

    //Get and verify user_id and session_id:
    let (parsed_form_data, user_id) = match authenticate(&mut payload).await {
        Some(data) => data,
        None => return response401,
    };

    //Get DATA_MANAGER:
    let mut data_manager_mutg = DATA_MANAGER.lock().unwrap();
    let data_manager = data_manager_mutg.deref_mut();

    //Get and parse `options` parameter:
    let options_json: Value = match get_options(&parsed_form_data) {
        Some(val) => val,
        None => return response400,
    };

    let playlist_name: &str = match options_json["name"].as_str() {
        Some(val) => val,
        None => return response400,
    };

    let mut playlist_video_ids_set: HashSet<u64> = HashSet::new();
    for video_id_json in match options_json["video_ids"].as_array() {
        Some(val) => val,
        None => return response400,
    } {
        let video_id: u64 = match video_id_json.as_u64() {
            Some(val) => val,
            None => return response400,
        };
        if !data_manager.has_video_by_id(&video_id) {
            return response400;
        }
        // playlist_video_ids.push(video_id);
        playlist_video_ids_set.insert(video_id);
    }

    let playlist_is_public: bool = match options_json["public"].as_bool() {
        Some(val) => val,
        None => return response400,
    };

    //Add playlist:
    match data_manager.add_playlist_iterator(
        &user_id,
        playlist_name,
        &mut playlist_video_ids_set.iter(),
        Some(playlist_video_ids_set.len()),
        playlist_is_public,
    ) {
        Some(result) => match result {
            Ok(_) => HttpResponse::Ok().finish(),
            Err(_) => response409,
        },
        None => response401,
    }
}

#[post("/user/remove_playlist")]
async fn remove_playlist(mut payload: Multipart) -> impl Responder {
    let response401 = HttpResponse::Unauthorized().finish();
    let response400 = HttpResponse::BadRequest().finish();

    //Get and verify user_id and session_id:
    let (parsed_form_data, user_id) = match authenticate(&mut payload).await {
        Some(data) => data,
        None => return response401,
    };

    //Get playlist name:
    let playlist_name: &str = match parsed_form_data.get("playlist_name") {
        Some(val) => match str::from_utf8(val) {
            Ok(name) => name,
            Err(_) => return response400,
        },
        None => return response400,
    };

    //Get DATA_MANAGER:
    let mut data_manager_mutg = DATA_MANAGER.lock().unwrap();
    let data_manager = data_manager_mutg.deref_mut();

    //Remove playlist:
    match data_manager.remove_playlist(&user_id, playlist_name) {
        Some(result) => {
            if !result {
                response401
            } else {
                HttpResponse::Ok().finish()
            }
        }
        None => response401,
    }
}

#[post("/user/add_to_playlist")]
async fn add_to_playlist(mut payload: Multipart) -> impl Responder {
    let response401 = HttpResponse::Unauthorized().finish();
    let response400 = HttpResponse::BadRequest().finish();
    let response404 = HttpResponse::NotFound().finish();

    //Get and verify user_id and session_id:
    let (parsed_form_data, user_id) = match authenticate(&mut payload).await {
        Some(data) => data,
        None => return response401,
    };

    //Get DATA_MANAGER:
    let mut data_manager_mutg = DATA_MANAGER.lock().unwrap();
    let data_manager = data_manager_mutg.deref_mut();

    //Get and parse options:
    let options_json: &Value = &match get_options(&parsed_form_data) {
        Some(val) => val,
        None => return response400,
    };
    let playlist_name = &match options_json["name"].as_str() {
        Some(val) => val,
        None => return response400,
    }
    .to_string();
    if !data_manager.has_playlist(&user_id, playlist_name).unwrap() {
        return response404;
    }

    for video_id_json in match options_json["video_ids"].as_array() {
        Some(val) => val,
        None => return response400,
    } {
        let video_id: u64 = match video_id_json.as_u64() {
            Some(val) => val,
            None => return response400,
        };
        if !data_manager.has_video_by_id(&video_id) {
            return response400;
        }
        data_manager.add_to_playlist(&user_id, playlist_name, video_id);
    }

    HttpResponse::Ok().finish()
}

#[post("/user/remove_from_playlist")]
async fn remove_from_playlist(mut payload: Multipart) -> impl Responder {
    let response401 = HttpResponse::Unauthorized().finish();
    let response400 = HttpResponse::BadRequest().finish();
    let response404 = HttpResponse::NotFound().finish();

    //Get and verify user_id and session_id:
    let (parsed_form_data, user_id) = match authenticate(&mut payload).await {
        Some(data) => data,
        None => return response401,
    };

    //Get DATA_MANAGER:
    let mut data_manager_mutg = DATA_MANAGER.lock().unwrap();
    let data_manager = data_manager_mutg.deref_mut();

    //Get and parse options:
    let options_json: &Value = &match get_options(&parsed_form_data) {
        Some(val) => val,
        None => return response400,
    };
    let playlist_name = &match options_json["name"].as_str() {
        Some(val) => val,
        None => return response400,
    }
    .to_string();
    if !data_manager.has_playlist(&user_id, playlist_name).unwrap() {
        return response404;
    }
    for video_id_json in match options_json["video_ids"].as_array() {
        Some(val) => val,
        None => return response400,
    } {
        let video_id: u64 = match video_id_json.as_u64() {
            Some(val) => val,
            None => return response400,
        };
        if !data_manager.has_video_by_id(&video_id) {
            return response400;
        }
        //Remove from playlist:
        data_manager.remove_from_playlist(&user_id, playlist_name, video_id);
    }

    HttpResponse::Ok().finish()
}

#[post("/user/playlist_set_publicity")]
async fn playlist_set_publicity(mut payload: Multipart) -> impl Responder {
    let response401 = HttpResponse::Unauthorized().finish();
    let response400 = HttpResponse::BadRequest().finish();
    let response404 = HttpResponse::NotFound().finish();

    //Get and verify user_id and session_id:
    let (parsed_form_data, user_id) = match authenticate(&mut payload).await {
        Some(data) => data,
        None => return response401,
    };

    //Get DATA_MANAGER:
    let mut data_manager_mutg = DATA_MANAGER.lock().unwrap();
    let data_manager = data_manager_mutg.deref_mut();

    //Get and parse options:
    let options_json: &Value = &match get_options(&parsed_form_data) {
        Some(val) => val,
        None => return response400,
    };
    let playlist_name = &match options_json["name"].as_str() {
        Some(val) => val,
        None => return response400,
    }
    .to_string();
    let playlist_is_public: bool = match options_json["public"].as_bool() {
        Some(val) => val,
        None => return response400,
    };

    //Set publicity:
    if data_manager
        .playlist_set_publicity(&user_id, playlist_name, playlist_is_public)
        .unwrap()
    {
        HttpResponse::Ok().finish()
    } else {
        response404
    }
}

#[derive(Deserialize)]
struct UPQuery {
    user_id: String,
    playlist_name: String,
}

#[get("/user/get_public_playlist")]
async fn get_public_playlist(query: Query<UPQuery>) -> impl Responder {
    let response404 = HttpResponse::NotFound().finish();

    let playlist_name = query.playlist_name.as_str();

    let data_manager_mutg = DATA_MANAGER.lock().unwrap();
    let data_manager = data_manager_mutg.deref();
    match data_manager.get_playlist(&query.user_id, playlist_name) {
        Some(playlist) => {
            if playlist.is_public() {
                HttpResponse::Ok().body(format!(
                    "{{\"name\": \"{}\", \"video_ids\": {}}}",
                    escape_str(playlist.get_name()),
                    make_json_list_from_num_list(playlist.get_video_ids().to_vec())
                ))
            } else {
                response404
            }
        }
        None => response404,
    }
}

#[post("/user/get_personal_playlist")]
async fn get_personal_playlist(mut payload: Multipart) -> impl Responder {
    let response401 = HttpResponse::Unauthorized().finish();
    let response400 = HttpResponse::BadRequest().finish();
    let response404 = HttpResponse::NotFound().finish();

    //Get and verify user_id and session_id:
    let (parsed_form_data, user_id) = match authenticate(&mut payload).await {
        Some(data) => data,
        None => return response401,
    };

    //Get playlist_name:
    let playlist_name: &str = match str::from_utf8(
        match parsed_form_data.get("playlist_name") {
            Some(v) => v,
            None => return response400,
        }
        .as_slice(),
    ) {
        Ok(val) => val,
        Err(_) => return response400,
    };

    //Get DATA_MANAGER:
    let mut data_manager_mutg = DATA_MANAGER.lock().unwrap();
    let data_manager = data_manager_mutg.deref_mut();
    match data_manager.get_playlist(&user_id, playlist_name) {
        Some(playlist) => HttpResponse::Ok().body(format!(
            "{{\"name\": \"{}\", \"video_ids\": {}, \"public\": {}}}",
            escape_str(playlist.get_name()),
            make_json_list_from_num_list(playlist.get_video_ids().to_vec()),
            playlist.is_public()
        )),
        None => response404,
    }
}

#[cfg(test)]
mod playlist_main_tests {
    use std::collections::HashMap;

    use actix_web::post;
    use curl::easy::Easy2;
    use json_escape::escape_str;
    use serde_json::Value;

    use crate::{
        file_handling::saveable::make_json_list_from_num_list,
        get_server_port,
        tests::actix_web_test_functions::{Collector, initialize_test_web},
    };

    fn json_string_from_options(options: &HashMap<String, String>) -> String {
        let mut result: String = '{'.to_string();

        for (i, (option_name, option_value)) in options.iter().enumerate() {
            if i != 0 {
                result.push(',');
            }
            result.push_str(format!("\"{}\": {}", *option_name, *option_value).as_str());
        }

        result.push('}');
        result
    }

    async fn send_playlist_options<F: Fn(&Value) + Send + 'static>(
        endpoint: &str,
        username: &str,
        session_id: u64,
        playlist_name: &str,
        video_ids: Option<&[u64]>,
        public: Option<bool>,
    ) -> Value {
        initialize_test_web().await;

        //Create the easy handle:
        let mut easy = Easy2::new(Collector::new());

        //Create the form:
        let mut form = curl::easy::Form::new();
        form.part("username")
            .contents(username.as_bytes())
            .add()
            .unwrap();
        form.part("session_id")
            .contents(&session_id.to_be_bytes())
            .add()
            .unwrap();
        {
            let options_str: String = {
                let mut options: HashMap<String, String> = HashMap::new();
                options.insert(
                    "name".to_string(),
                    format!("\"{}\"", escape_str(playlist_name)),
                );
                if let Some(vi_unwr) = video_ids {
                    options.insert(
                        "video_ids".to_string(),
                        format!("\"{}\"", make_json_list_from_num_list(vi_unwr.to_vec())),
                    );
                }
                if let Some(pub_unwr) = public {
                    options.insert(
                        "public".to_string(),
                        (if pub_unwr { "true" } else { "false" }).to_string(),
                    );
                }

                json_string_from_options(&options)
            };

            println!(
                "Sending the following \"options\" data to the server (endpoint: \"{endpoint}\") with username=\"{username}\" and session_id={session_id}: {options_str}",
            );

            form.part("options")
                .contents(options_str.as_bytes())
                .add()
                .unwrap();
        }

        //Set the url:
        easy.url(format!("http://127.0.0.1:{}{endpoint}", get_server_port()).as_str())
            .unwrap();

        //Set POST data:
        easy.post(true).unwrap();
        easy.httppost(form).unwrap();

        //Perform the request:
        easy.perform().unwrap();

        //Get data:
        let response_contents = easy.get_ref();
        let response_data = response_contents.get_data();
        println!("Response code: {}", easy.response_code().unwrap());
        println!("Response data: {}", str::from_utf8(response_data).unwrap());

        //Return JSON data:
        serde_json::from_slice(response_data).unwrap()
    }
}
