# Casa Bonita

Быстрое нативное десктопное приложение для чтения и хранения локальной библиотеки электронных книг под Linux, написанное на Rust с использованием GTK4, Libadwaita и SQLite.

| Компонент | Технология | Официальный ресурс |
| :--- | :--- | :--- |
| Язык программирования | Rust | [rust-lang.org](https://www.rust-lang.org/) |
| Графический интерфейс | GTK4 & Libadwaita | [gtk.org](https://www.gtk.org/) / [gnome.pages.gitlab.gnome.org/libadwaita](https://gnome.pages.gitlab.gnome.org/libadwaita/) |
| База данных | SQLite (`rusqlite`) | [sqlite.org](https://www.sqlite.org/) |
| Миграции БД | Refinery | [github.com/rust-db/refinery](https://github.com/rust-db/refinery) |
| Целевая платформа | Linux (Wayland) | — |


## Возможности

* **Поддержка форматов:** нативный разбор `.epub`, `.fb2` и `.txt` (включая автоматическое определение кодировок UTF-8 и Windows-1251, а также извлечение метаданных и обложек).
* **Библиотека:** авторизация и регистрация, фильтрация по полкам (*Все книги*, *Недавно открытые*, *Избранное*, *Прочитано*) и гибкая сортировка.
* **Читалка и типографика:** постраничная разбивка глав, оценка оставшегося времени чтения, автоматическое сохранение и восстановление прогресса до страницы, а также настройка фона страницы, размера шрифта и ширины строки.
* **Заметки и закладки:** выделение фрагментов текста, прикрепление комментариев и быстрый переход к сохранённым аннотациям из боковой панели.

## Статус проекта и дорожная карта

> **Базовый функционал чтения, парсинга форматов, работы с БД и набор интеграционных тестов реализованы и работают.

* [x] Парсеры EPUB, FB2 и TXT с извлечением обложек
* [x] Хранение данных в SQLite с миграциями схемы
* [x] Книжная полка и экран чтения на GTK4 / Libadwaita
* [x] Авторизация и регистрация
* [x] Прогресс чтения
* [x] Поиск по библиотеке 
* [ ] Упаковка в пакеты для Nixpkgs / Flatpak

## Архитектура

Репозиторий организован как многокрейтовый Cargo workspace для чёткого разделения бизнес-логики, слоя хранения данных, парсеров и графического интерфейса:

```text
Casa-Bonita/
├── crates/
│   ├── core/       # Доменные модели (Book, Chapter, Note, ReadingProgress) и типы ошибок
│   ├── db/         # Управление подключениями SQLite, миграции и репозитории данных
│   ├── parsers/    # Парсеры форматов EPUB, FB2 и TXT
│   └── ui/         # Интерфейс GTK4 / Libadwaita, состояние читалки, пагинация и настройки
└── Cargo.toml
```

## Начало работы

### Зависимости

Убедитесь, что в системе установлены актуальный инструментарий Rust (`rustc` / `cargo`), а также библиотеки разработки для GTK4, Libadwaita и SQLite:

* **Fedora / RHEL:** `sudo dnf install gtk4-devel libadwaita-devel sqlite-devel`
* **Ubuntu / Debian:** `sudo apt install libgtk-4-dev libadwaita-1-dev libsqlite3-dev`
* **Arch Linux:** `sudo pacman -S gtk4 libadwaita sqlite`
* **Nix / NixOS:** укажите `gtk4`, `libadwaita`, `sqlite`, `pkg-config` и `rustc`/`cargo` в вашем `mkShell`. Флейка не будет.

### Сборка и запуск

```bash
git clone [https://github.com/Gransurg/Casa-Bonita.git](https://github.com/Gransurg/Casa-Bonita.git)
cd Casa-Bonita

cargo build --release --workspace
cargo run --release
```

## Тестирование

В проекте реализованы модульные и интеграционные тесты с использованием изолированных баз данных SQLite в памяти и временных директорий:

```bash
# Запуск всех тестов по workspace
cargo test --workspace

# Запуск интеграционных наборов для отдельных крейтов
cargo test -p ebook-core --test core_integration
cargo test -p ebook-db --test db_integration
cargo test -p ebook-parsers --test parsers_integration
cargo test -p ebook-ui --test ui_logic_integration
```

## Оционально

Поскольку **Casa Bonita** построен на базе GTK4 и Libadwaita, при использовании Wayland-композиторов и тайлинговых оконных менеджеров системную тему, иконки, курсоры и параметры сглаживания шрифтов удобно настраивать через [`nwg-look`](https://github.com/nwg-piotr/nwg-look).
