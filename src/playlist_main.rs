use std::{
    collections::{HashMap, HashSet},
    ops::{Deref, DerefMut},
};

use actix_multipart::Multipart;
use actix_web::{HttpResponse, Responder, get, post, web::Query};
use serde_json::Value;

use crate::{
    DATA_MANAGER,
    file_handling::saveable::make_json_list_from_strings,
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

    let public_playlist_names: Vec<String> = match data_manager.get_playlist_names(&user_id) {
        Some(res) => res,
        None => return HttpResponse::NotFound().finish(),
    };

    HttpResponse::Ok().body(format!(
        "{{\"public_playlist_names\": {}}}",
        make_json_list_from_strings(&public_playlist_names)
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
