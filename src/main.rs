
use axum::{extract::{Path, State}, routing::{get, post}, Json, Router, response::{IntoResponse, Response}};
use axum::http::StatusCode;
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};
use thiserror::Error;

#[derive(Debug, Serialize, Deserialize)]
struct User {
    id: i32,
    name: String,
    email: String,
}

#[derive(Debug, Deserialize)]
struct NewUser {
    name: String,
    email: String,
}


#[derive(Debug, Error)]
enum AppError {
    #[error("Database error: {0}")]
    Database(#[from] rusqlite::Error),
    #[error("Not found")]
    NotFound,
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        match self {
            AppError::Database(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
            AppError::NotFound => (StatusCode::NOT_FOUND, "Not found").into_response(),
        }
    }
}

type Db = Arc<Mutex<Connection>>;

async fn create_user(State(db): State<Db>, Json(payload): Json<NewUser>) -> Result<impl IntoResponse, AppError> {
    let conn = db.lock().unwrap();
    conn.execute(
        "INSERT INTO users (name, email) VALUES (?1, ?2)",
        params![payload.name, payload.email],
    )?;
    let id = conn.last_insert_rowid() as i32;
    Ok((StatusCode::CREATED, Json(User { id, name: payload.name, email: payload.email })))
}

async fn get_user(State(db): State<Db>, Path(id): Path<i32>) -> Result<impl IntoResponse, AppError> {
    let conn = db.lock().unwrap();
    let mut stmt = conn.prepare("SELECT id, name, email FROM users WHERE id = ?1")?;
    let user = stmt.query_row(params![id], |row| {
        Ok(User {
            id: row.get(0)?,
            name: row.get(1)?,
            email: row.get(2)?,
        })
    }).map_err(|_| AppError::NotFound)?;
    Ok(Json(user))
}

async fn update_user(State(db): State<Db>, Path(id): Path<i32>, Json(payload): Json<NewUser>) -> Result<impl IntoResponse, AppError> {
    let conn = db.lock().unwrap();
    let affected = conn.execute(
        "UPDATE users SET name = ?1, email = ?2 WHERE id = ?3",
        params![payload.name, payload.email, id],
    )?;
    if affected == 0 {
        return Err(AppError::NotFound);
    }
    Ok(Json(User { id, name: payload.name, email: payload.email }))
}

async fn delete_user(State(db): State<Db>, Path(id): Path<i32>) -> Result<impl IntoResponse, AppError> {
    let conn = db.lock().unwrap();
    let affected = conn.execute("DELETE FROM users WHERE id = ?1", params![id])?;
    if affected == 0 {
        return Err(AppError::NotFound);
    }
    Ok(StatusCode::NO_CONTENT)
}

async fn list_users(State(db): State<Db>) -> Result<impl IntoResponse, AppError> {
    let conn = db.lock().unwrap();
    let mut stmt = conn.prepare("SELECT id, name, email FROM users")?;
    let users: Vec<User> = stmt.query_map([], |row| {
        Ok(User {
            id: row.get(0)?,
            name: row.get(1)?,
            email: row.get(2)?,
        })
    })?
    .filter_map(Result::ok)
    .collect();
    Ok(Json(users))
}

#[tokio::main]
async fn main() {
    let conn = Connection::open("app.db").unwrap();
    conn.execute(
        "CREATE TABLE IF NOT EXISTS users (id INTEGER PRIMARY KEY, name TEXT NOT NULL, email TEXT NOT NULL)",
        [],
    ).unwrap();
    let db = Arc::new(Mutex::new(conn));

    let app = Router::new()
        .route("/users", post(create_user).get(list_users))
        .route("/users/{id}", get(get_user))
        .route("/users/{id}", axum::routing::put(update_user))
        .route("/users/{id}", axum::routing::delete(delete_user))
        .with_state(db);

    println!("Server running on http://localhost:3000");
    // run our app with hyper, listening globally on port 3000
    let listener = tokio::net::TcpListener::bind("0.0.0.0:3000").await.unwrap();
    axum::serve(listener, app).await.unwrap();
}
