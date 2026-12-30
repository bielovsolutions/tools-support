# Сервер Tools Support

[English](README.md) · **Русский**

Хранит команду и токены, раздаёт базовые триггеры и новые версии приложения.
Нужны: сервер с Linux (x86-64, хватит 1 ГБ памяти) и домен, например `tools.example.com`.

## Сборка

В архиве релиза программа уже лежит. Из исходников её собирают так, из корня репозитория:

```sh
RUSTFLAGS="-C target-feature=+crt-static" cargo build --release --target x86_64-unknown-linux-gnu -p ts-server
cp target/x86_64-unknown-linux-gnu/release/tools-support-server deploy/
```

## Установка с Docker

1. Направьте домен на IP сервера (запись A) и откройте порты 80 и 443.
2. Поставьте [Docker](https://docs.docker.com/engine/install/).
3. Загрузите эту папку на сервер, зайдите в неё и запустите:

   ```sh
   sudo sh install.sh tools.example.com
   ```

Сертификат для https получится сам. В конце скрипт покажет **код установки**: он нужен первому руководителю.
Код лежит и в `data/setup-code.txt`, пока им не воспользовались.

## Приложение для команды

1. Распакуйте `ToolsSupport-1.0.0.zip`, откройте `server.txt` и впишите свой адрес: `https://tools.example.com` (без решётки).
2. Запакуйте папку обратно в `ToolsSupport.zip` и раздайте команде. Удобнее положить архив в `data` на сервере:
   тогда он скачивается по адресу `https://tools.example.com/download`.

## Первый руководитель

1. В папке приложения открыть `lead.cmd` и ввести `lead`.
2. Ответить на вопросы: имя, фамилия, код установки.
3. Скопировать токен и вставить его на экране входа. Войти нужно за 7 дней.

Дальше токены создаются в приложении: «Команда» → «Создать токен».

| Роль | Кому создаёт токены | Кого меняет и убирает |
|---|---|---|
| Руководитель | любой роли, в том числе руководителю | всех, кроме себя |
| Старший смены | агентам своей смены | агентов своей смены |
| Агент | никому | никого |

## Папка data

| Файл | Кто кладёт | Зачем |
|---|---|---|
| `team.json` | сервер | Команда. Самих токенов в файле нет, только отпечатки. **Делайте копию этого файла.** |
| `setup-code.txt` | сервер | Код для первого руководителя. Исчезает, когда он вошёл. |
| `base.txt` | вы | Базовые триггеры. Новым людям загрузятся сами, остальные увидят кнопку «Обновить с сервера». |
| `ToolsSupport.zip` и `version.txt` | вы | Новая версия приложения. В `version.txt` только номер, например `1.1.0`. На Главной появится «Скачать». |

Перезапускать сервер после замены файлов не нужно. Если сервер не видит новый файл, запустите `install.sh` ещё раз: он поправит права.

## Все руководители потеряли токены

```sh
sudo touch data/new-lead
sudo docker compose restart server
sudo cat data/setup-code.txt
```

Это новый код установки. Дальше как с первым руководителем. Остальные участники остаются на месте.

## Обслуживание

```sh
sudo docker compose ps              # работает ли
sudo docker compose logs server     # кто что менял в команде
sudo sh install.sh                  # обновить: сначала замените файлы папки, data не трогайте
```

## Без Docker

```sh
sudo mkdir -p /opt/tools-support
sudo cp tools-support-server /opt/tools-support/ && sudo chmod 755 /opt/tools-support/tools-support-server
sudo cp tools-support.service /etc/systemd/system/
sudo systemctl enable --now tools-support
sudo cat /var/lib/tools-support/setup-code.txt
```

Сервер слушает `127.0.0.1:8080` по http. Перед ним обязательно нужен nginx или Caddy с сертификатом:
приложение не отправит токен на внешний адрес без https.

## Проверка на своём компьютере

1. Запустите `cargo run --release -p ts-server` или `windows-test/tools-support-server.exe` из архива. Рядом появится папка `data` с кодом.
2. В `server.txt` приложения впишите `http://127.0.0.1:8080`.

---

Дизайн и разработка от начала до конца: [Bielov Solutions](https://www.bielovsolutions.com)
