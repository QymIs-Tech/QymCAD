# Участие в разработке

[English](CONTRIBUTING.md) · **Русский**

Проект принимает правки на общих условиях: код идёт под той же лицензией, что и весь остальной —
[AGPL-3.0-or-later](LICENSE).

## Как взять задачу

Работа перечислена в [issues](https://github.com/QymIs-Tech/QymCAD/issues), и больше нигде.

- **Что можно брать**, помечено `help wanted`, или `good first issue`, когда задача маленькая и лежит в одном
  месте. Issue без этих меток — отчёт или предложение, о котором ещё не договорились: спросите в нём, прежде
  чем начинать.
- **Напишите в issue «беру»**, и сопровождающий назначит её на вас — чтобы одно дело не делали двое.
- **Две недели.** Назначенной задаче, о которой 12 дней нет вестей, бот задаёт вопрос; на 14-й день она снова
  свободна. Комментарий оставляет её за вами, а открытый pull request со ссылкой на неё — всё время, пока он
  открыт.
- **Pull request называет задачу**: `Fixes #N` — и issue закроется, когда его вольют.
- **Крупное** — новый инструмент, формат файла, верстак — лучше сначала обсудить в issue. Крупный pull
  request без обсуждения тоже примем: issue под него заведём тогда.
- **Новое issue** проверяет тот, кто до него добрался первым: комментарий «у меня повторяется / нет» со
  сборкой и системой полезнее, чем палец вверх.

## Подпись коммита (DCO)

Каждый коммит должен нести строку `Signed-off-by`. Она добавляется флагом `-s`:

```bash
git commit -s -m "краткое описание"
```

Строка означает, что автор правки согласен с Developer Certificate of Origin 1.1 — подтверждает, что
вправе передать этот код проекту. Права на свой код автор сохраняет за собой; передаётся только
разрешение распространять его под лицензией проекта.

Текст соглашения приводится дословно, как принято:

```
Developer Certificate of Origin
Version 1.1

Copyright (C) 2004, 2006 The Linux Foundation and its contributors.

Everyone is permitted to copy and distribute verbatim copies of this
license document, but changing it is not allowed.

Developer's Certificate of Origin 1.1

By making a contribution to this project, I certify that:

(a) The contribution was created in whole or in part by me and I
    have the right to submit it under the open source license
    indicated in the file; or

(b) The contribution is based upon previous work that, to the best
    of my knowledge, is covered under an appropriate open source
    license and I have the right under that license to submit that
    work with modifications, whether created in whole or in part
    by me, under the same open source license (unless I am
    permitted to submit under a different license), as indicated
    in the file; or

(c) The contribution was provided directly to me by some other
    person who certified (a), (b) or (c) and I have not modified
    it.

(d) I understand and agree that this project and the contribution
    are public and that a record of the contribution (including all
    personal information I submit with it, including my sign-off) is
    maintained indefinitely and may be redistributed consistent with
    this project or the open source license(s) involved.
```

## Прежде чем присылать правку

- **История остаётся линией.** `main` принимает pull request только перемоткой, и мерж-коммит при этом
  выбрасывается. Догоняйте `main` командой `git rebase origin/main`, а не вливанием `main` в свою ветку.

- **Прогон должен быть зелёным.** `python3 tools/gate.py fast` (или хотя бы `cargo test --workspace` и
  `cargo check --workspace --all-targets`); смотреть код возврата cargo, а не хвост вывода.
- **Код приходит со своими проверками.** То, чего не покрывают уже имеющиеся проверки, pull request
  покрывает сам: `#[test]` рядом с кодом или файл в `tests/` крейта; новый инструмент несёт ещё свой
  контракт (`crates/qymcad-harness/tests/contracts`) и шаг цепочки живого использования
  (`crates/qymcad-harness/src/user_case.rs`). Код и проверки принимаются вместе; pull request, меняющий код
  крейта без единой проверки, останавливает задание `tests come with code`. Правке, которой проверка не
  нужна, — комментарий, слово, опечатка — сопровождающий ставит метку `no-test-needed`.
- **Исправление сопровождается проверкой** в том же слое, где живёт беда. Проверка обязана краснеть
  до исправления: зелёная до него не проверяет ничего. Pull request называет проверки и говорит, как
  видели красноту.
- **Все проверки зелёные** — и имевшиеся, и новые. Pull request с красной проверкой не вливается.
- **Комментарии и сообщения проверок — по-английски**, только ASCII (`->`, `deg`, `mm^2`). Строки
  интерфейса — только через каталог `i18n/`, не в коде: модуль возвращает `Phrase` (ключ с типизированными
  аргументами), и только интерфейс превращает его в слова. Голос интерфейса описан в
  [`i18n/README.md`](i18n/README.md).
- **Новые строки интерфейса обязательны только на английском.** Если вы знаете другие языки каталога,
  добавьте строки и на них. Остальные переводы допишут сопровождающие.
- **Код отформатирован rustfmt.** Перед отправкой запустите `cargo fmt`; раскладку задаёт `rustfmt.toml`,
  и проверки не пропустят дерево, которое `cargo fmt --check` изменил бы. Один раз после клонирования:
  `git config core.hooksPath tools/hooks` — тогда каждый коммит проверит раскладку (секунда), а каждый пуш
  поищет личное.
- **clippy молчит.** Каждое замечание clippy — ошибка в манифесте; перед отправкой запустите `cargo clippy
  --workspace --all-targets`. Замечание исправляют, а не глушат: никаких `#[allow(clippy::...)]`.
- **Значения говорят, что они такое.** Группа значений, которая ходит вместе, — структура с именованными
  полями, а не кортеж, не список кортежей и не псевдоним типа для кортежа. Переключатель — перечисление, а
  не `bool`. Функция не берёт больше пяти аргументов и не берёт двух соседей одного типа (`bool, bool`,
  `f64, f64`): два соседа одного типа меняются местами, и это всё равно компилируется.

  ```rust
  // не принимается
  fn field(ui: &mut Ui, id: Id, text: &str, hint: &str, valid: &dyn Fn(&str) -> bool, with_list: bool, autofocus: bool)
  let rows: Vec<(&str, fn(&mut Session))> = vec![("move", |s| ...)];

  // принимается
  pub struct FieldWords<'a> { pub text: &'a str, pub hint: &'a str }
  pub struct FieldRules<'a> { pub valid: &'a dyn Fn(&str) -> bool, pub list: NameList, pub focus: Focus }
  fn field(ui: &mut Ui, id: Id, words: FieldWords, rules: FieldRules)
  struct Row { what: &'static str, make: fn(&mut Session) }
  ```
- **Исходный файл — не длиннее 800 строк**; длиннее — делится на модули по тому, что они держат.
- **Никаких подделок в проверках.** Проверка гоняет настоящие крейты — настоящее ядро, настоящий сеанс,
  настоящие инструменты, программу через `qymcad-harness`, — а не заглушку или имитацию крейта программы.
- **Предупреждений ноль.** `dead_code` и `unused_must_use` запрещены в манифесте: написанное и не
  подключённое краснит сборку сразу.
- **Каждый pull request проверяется на Linux** теми же воротами, что и у разработчика: `python3
  tools/gate.py fast` (раскладка, сборка, clippy, правила кода, карты, собственные проверки каждого
  крейта, кроме окна), проверки окна и пробы времени. Быстрый уровень, запущенный до отправки,
  сберегает круг. Если проверка покраснела, задание называет её имя, а что она сказала — в артефактах
  прогона `gate-logs-…`.

## Работа с ИИ-агентом

В репозитории лежат правила и порядок работы для Claude Code: [`CLAUDE.md`](CLAUDE.md) (правила кода, агент
читает их при старте), [`ARCHITECTURE.md`](ARCHITECTURE.md) и скилы в `.claude/skills/`, которые агент
подхватывает сам:

- `qymcad-find-before-write` — перед любой новой функцией, типом или помощником существующая дверь ищется по
  [`MAP.md`](MAP.md), README крейта и его описи; второй путь к одной работе на ревью не принимается;
- `qymcad-gate-in-shards` — как весь гейт прогоняется по шагам и долями.

## Взгляд на правку: повторы и сложность

`python3 tools/review.py` смотрит на правку рабочего дерева перед коммитом; `--range origin/main..HEAD` — на коммиты,
которые сейчас уйдут. Он говорит две вещи, каждую с `путь:строка`:

- **повторы** — каждая функция, которую трогает правка, сравнивается по форме синтаксического дерева с каждой
  функцией `crates/` и `examples/`, проверки тоже ([dryer](https://github.com/unclebob/dryer)); пара от 0.82 и выше —
  одна и та же работа, написанная дважды, и она сводится в одну дверь;
- **сложность** — у каждой тронутой функции продуктового кода её цикломатическая сложность, а с `--coverage "-p
  <крейт> --test <файл>"` (проверки правки, можно несколько раз) ещё покрытие и оценка CRAP
  ([crapper](https://github.com/unclebob/crapper)); выше 10 функция дробится, покрывается проверками, или то и другое.

Оба инструмента живут вне дерева. Один раз:

```sh
git clone https://github.com/unclebob/dryer ~/src/dryer && python3 -m venv ~/src/dryer/.venv \
  && ~/src/dryer/.venv/bin/pip install -e ~/src/dryer
git clone https://github.com/unclebob/crapper ~/src/crapper && python3 -m venv ~/src/crapper/.venv \
  && ~/src/crapper/.venv/bin/pip install -e ~/src/crapper
cargo install cargo-llvm-cov --locked      # или пакет своей системы (Arch: pacman -S cargo-llvm-cov)
export QYMCAD_DRYER=~/src/dryer QYMCAD_CRAPPER=~/src/crapper
```

Инструмент, который не назван, даёт `PASSED OVER`, и его часть пропускается. Без `--coverage` прогон идёт около
полуминуты; с проверками одного небольшого крейта — около трёх минут в первый раз (сборка под покрытием делается один
раз, в `target/llvm-cov-target`).

Pull request, сделанный с агентом, проверяется теми же воротами и теми же проверками, что и сделанный руками,
и его автор отвечает за него так же.

Сборка из исходников и упаковка описаны в [`packaging/README.md`](packaging/README.md). Ядро — наш форк
OCCT 8.0.1 ([QymIs-Tech/OCCT](https://github.com/QymIs-Tech/OCCT), тег назван там же в разделе «The kernel»), собранный
из исходников строкой `cmake` оттуда же: то ядро, на котором программа проверяется, с нашими правками,
с `BUILD_RELEASE_DISABLE_EXCEPTIONS=OFF`, чтобы проверки OCCT остались, и с переводом сигналов, чтобы сбой внутри OCCT
становился отказом. Другая версия собирается с предупреждением; обычный OCCT 8.0.1 соберётся без него, но без наших
правок.
