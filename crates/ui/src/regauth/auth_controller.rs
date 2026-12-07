use rusqlite::{Connection, Error as SqliteError, ErrorCode};
use std::cell::RefCell;
use std::rc::Rc;

pub fn handle_login(
    db_conn: Rc<RefCell<Connection>>,
    email: String,
    password: String,
    on_success: impl Fn(String) + 'static,
    on_error: impl Fn(&str) + 'static,
) {
    let email = email.trim().to_string();

    if email.is_empty() || password.is_empty() {
        on_error("Заполните все поля");
        return;
    }

    let conn = db_conn.borrow();
    match ebook_db::UserRepository::find_by_username(&conn, &email) {
        Ok(Some(user)) => match bcrypt::verify(&password, &user.password_hash) {
            Ok(true) => {
                let display_name = email
                    .split('@')
                    .next()
                    .filter(|s| !s.is_empty())
                    .unwrap_or(&email)
                    .to_string();

                on_success(display_name);
            }
            Ok(false) => on_error("Неверный пароль"),
            Err(_) => on_error("Не удалось проверить пароль"),
        },
        Ok(None) => on_error("Аккаунт с таким email не найден"),
        Err(err) => on_error(&format!("Ошибка базы данных: {err}")),
    }
}

pub fn handle_register(
    db_conn: Rc<RefCell<Connection>>,
    _name: String,
    email: String,
    password: String,
    on_success: impl Fn() + 'static,
    on_error: impl Fn(&str) + 'static,
) {
    let email = email.trim().to_string();

    if email.is_empty() || password.is_empty() {
        on_error("Заполните все поля");
        return;
    }

    let conn = db_conn.borrow();

    match ebook_db::UserRepository::find_by_username(&conn, &email) {
        Ok(Some(_)) => {
            on_error("Этот email уже зарегистрирован");
            return;
        }
        Err(err) => {
            on_error(&format!("Ошибка базы данных: {err}"));
            return;
        }
        Ok(None) => {}
    }

    let Ok(hashed_pass) = bcrypt::hash(&password, 4) else {
        on_error("Ошибка шифрования пароля");
        return;
    };

    match ebook_db::UserRepository::insert_user(&conn, &email, &hashed_pass) {
        Ok(_) => on_success(),
        Err(SqliteError::SqliteFailure(err, _))
            if err.code == ErrorCode::ConstraintViolation =>
        {
            on_error("Этот email уже зарегистрирован");
        }
        Err(err) => {
            on_error(&format!("Не удалось сохранить аккаунт: {err}"));
        }
    }
}
