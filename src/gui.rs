#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use reqwest::blocking::Client;
use reqwest::StatusCode;
use serde::{Deserialize, Serialize};
use slint::slint;
use std::rc::Rc;
use std::time::Duration;

slint! {
    import { Button, LineEdit, HorizontalBox, VerticalBox } from "std-widgets.slint";

    export struct UserRow { id: int, id_text: string, name: string, email: string }

    export component UsersApp inherits Window {
        width: 600px;
        height: 420px;
        title: "User Manager";

        in-out property <string> name;
        in-out property <string> email;
        in-out property <bool> is_editing;
        in-out property <int> selected_id;

        callback create_requested(string, string);
        callback update_requested(int, string, string);
        callback delete_requested(int);
        callback refresh_requested();

        in-out property <[UserRow]> users;

        VerticalBox {
            spacing: 8px;
            Text { text: "Users"; font-size: 20px; }
            HorizontalBox {
                spacing: 8px;
                Text { text: "Name:"; }
                LineEdit { text <=> root.name; }
                Text { text: "Email:"; }
                LineEdit { text <=> root.email; }
                Button { text: "Add"; clicked => { root.create_requested(root.name, root.email); } }
                Button { text: "Refresh"; clicked => { root.refresh_requested(); } }
            }

            VerticalBox {
                spacing: 6px;
                for user[i] in users: HorizontalBox {
                    spacing: 8px;
                    Text { text: user.id_text; width: 40px; }
                    Text { text: user.name; width: 160px; }
                    Text { text: user.email; width: 200px; }
                    Button { text: "Edit"; clicked => { root.name = user.name; root.email = user.email; root.is_editing = true; root.selected_id = user.id; } }
                    Button { text: "Update"; clicked => { root.update_requested(user.id, root.name, root.email); } }
                    Button { text: "Delete"; clicked => { root.delete_requested(user.id); } }
                }
            }
        }
    }
}

const BASE_URL: &str = "http://127.0.0.1:3000";

#[derive(Debug, Clone, Deserialize, Serialize)]
struct ApiUser { id: i32, name: String, email: String }

#[derive(Debug, Clone, Deserialize, Serialize)]
struct NewUser { name: String, email: String }

fn http_client() -> Client {
    Client::builder()
        .timeout(Duration::from_secs(5))
        .build()
        .expect("client")
}

fn api_list_users() -> Result<Vec<UserRow>, String> {
    let client = http_client();
    let resp = client
        .get(format!("{BASE_URL}/users"))
        .send()
        .map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        return Err(format!("GET /users failed: {}", resp.status()));
    }
    let items: Vec<ApiUser> = resp.json().map_err(|e| e.to_string())?;
    let mapped = items
        .into_iter()
        .map(|u| UserRow { id: u.id, id_text: u.id.to_string().into(), name: u.name.into(), email: u.email.into() })
        .collect();
    Ok(mapped)
}

fn api_create_user(name: &str, email: &str) -> Result<(), String> {
    let client = http_client();
    let resp = client
        .post(format!("{BASE_URL}/users"))
        .json(&NewUser { name: name.to_string(), email: email.to_string() })
        .send()
        .map_err(|e| e.to_string())?;
    if resp.status() == StatusCode::CREATED || resp.status().is_success() { Ok(()) } else { Err(format!("POST /users: {}", resp.status())) }
}

fn api_update_user(id: i32, name: &str, email: &str) -> Result<(), String> {
    let client = http_client();
    let resp = client
        .put(format!("{BASE_URL}/users/{id}"))
        .json(&NewUser { name: name.to_string(), email: email.to_string() })
        .send()
        .map_err(|e| e.to_string())?;
    if resp.status().is_success() { Ok(()) } else { Err(format!("PUT /users/{id}: {}", resp.status())) }
}

fn api_delete_user(id: i32) -> Result<(), String> {
    let client = http_client();
    let resp = client
        .delete(format!("{BASE_URL}/users/{id}"))
        .send()
        .map_err(|e| e.to_string())?;
    if resp.status().is_success() { Ok(()) } else { Err(format!("DELETE /users/{id}: {}", resp.status())) }
}

fn main() {
    let ui = UsersApp::new().unwrap();
    let weak = ui.as_weak();
    let refresh: Rc<dyn Fn()> = {
        let weak = weak.clone();
        Rc::new(move || {
            let weak = weak.clone();
            std::thread::spawn(move || {
                let result = api_list_users();
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(ui) = weak.upgrade() {
                        if let Ok(users_vec) = result {
                            let model: Rc<slint::VecModel<UserRow>> = Rc::new(slint::VecModel::from(users_vec));
                            ui.set_users(model.into());
                        }
                    }
                });
            });
        })
    };

    // Initial load
    (refresh.clone())();

    {
    let weak_c = weak.clone();
        ui.on_create_requested(move |name, email| {
            let name = name.trim().to_string();
            let email = email.trim().to_string();
            if name.is_empty() || email.is_empty() { return; }
        let weak_in = weak_c.clone();
        std::thread::spawn(move || {
                let _ = api_create_user(&name, &email);
                // Refresh UI after creating
                let result = api_list_users();
                let _ = slint::invoke_from_event_loop(move || {
            if let Some(ui) = weak_in.upgrade() {
                        if let Ok(users_vec) = result {
                            let model: Rc<slint::VecModel<UserRow>> = Rc::new(slint::VecModel::from(users_vec));
                            ui.set_users(model.into());
                        }
                    }
                });
            });
        });
    }

    {
    let weak_c = weak.clone();
        ui.on_update_requested(move |id, name, email| {
            let name = name.trim().to_string();
            let email = email.trim().to_string();
        let weak_in = weak_c.clone();
        std::thread::spawn(move || {
                let _ = api_update_user(id, &name, &email);
                let result = api_list_users();
                let _ = slint::invoke_from_event_loop(move || {
            if let Some(ui) = weak_in.upgrade() {
                        if let Ok(users_vec) = result {
                            let model: Rc<slint::VecModel<UserRow>> = Rc::new(slint::VecModel::from(users_vec));
                            ui.set_users(model.into());
                        }
                    }
                });
            });
        });
    }

    {
    let weak_c = weak.clone();
        ui.on_delete_requested(move |id| {
        let weak_in = weak_c.clone();
        std::thread::spawn(move || {
                let _ = api_delete_user(id);
                let result = api_list_users();
                let _ = slint::invoke_from_event_loop(move || {
            if let Some(ui) = weak_in.upgrade() {
                        if let Ok(users_vec) = result {
                            let model: Rc<slint::VecModel<UserRow>> = Rc::new(slint::VecModel::from(users_vec));
                            ui.set_users(model.into());
                        }
                    }
                });
            });
        });
    }

    ui.on_refresh_requested(move || {
        refresh();
    });

    ui.run().unwrap();
}
