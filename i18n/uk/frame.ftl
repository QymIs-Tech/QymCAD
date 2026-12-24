### Каркас програми: господар інструментів, реєстр команд, плагіни, малювання вигляду, оболонка панелей,
### налаштування та спільні віджети. Підстановки { $name } несуть дані від програми — їх не змінюють.

## qymcad-tool: що каже господар інструментів

tool-pick-not-taken = Інструмент не бере те, що вказано. Вкажіть те, що просить смуга інструмента
tool-slot-full = { $count ->
    [one] Вибрано { $count } елемент — стільки, скільки бере цей інструмент. Клацніть вибраний елемент, щоб звільнити його, потім виберіть інший
    [few] Вибрано { $count } елементи — стільки, скільки бере цей інструмент. Клацніть вибраний елемент, щоб звільнити його, потім виберіть інший
   *[other] Вибрано { $count } елементів — стільки, скільки бере цей інструмент. Клацніть вибраний елемент, щоб звільнити його, потім виберіть інший
}
tool-no-such-item = { $count ->
    [0] Ще нічого не вибрано, тож значенню немає до якого елемента йти. Спочатку виберіть елементи
    [one] Вибрано лише { $count } елемент, тож значенню немає до якого елемента йти
    [few] Вибрано лише { $count } елементи, тож значенню немає до якого елемента йти
   *[other] Вибрано лише { $count } елементів, тож значенню немає до якого елемента йти
}
tool-wants-value = Введіть значення для поля «{ $field }»
tool-nothing-to-apply = Цей інструмент лише вимірює: застосовувати нічого. Esc закриває його
tool-nothing-changed = Нічого не змінилося: значення ті самі, що й раніше
tool-session-busy = Документ відкривається. Застосуйте ще раз, коли він відкриється
tool-applying = Попереднє застосування ще триває. Дочекайтеся, поки воно завершиться
tool-not-registered = Потрібного інструмента в програмі немає. Повідомте про це через Довідка -> Повідомити про проблему
tool-product-mismatch = Інструмент дав результат того виду, якого він не оголошує. Повідомте про це через Довідка -> Повідомити про проблему
tool-unknown-key = Інструменту передано ключ { $key }, якого він не оголошує. Повідомте про це через Довідка -> Повідомити про проблему
tool-no-section = Верстак, до якого належить цей запит, вимкнено або не встановлено
tool-registered-twice = { $count ->
    [one] { $count } інструмент зареєстровано двічі під тією самою назвою
    [few] { $count } інструменти зареєстровано двічі під тими самими назвами
   *[other] { $count } інструментів зареєстровано двічі під тими самими назвами
}
name-set-numbered = { $name }: набір { $n } ({ $count })
name-numbered = { $name } ({ $n })

## qymcad-tool: команди

cmd-unknown = Цієї команди в програмі немає. Повідомте про це через Довідка -> Повідомити про проблему
cmd-needs-sketch = Ця команда працює у відкритому ескізі. Спочатку відкрийте ескіз
cmd-needs-part = Ця команда працює в деталі. Спочатку відкрийте деталь
cmd-needs-assembly = Ця команда працює у збірці. Спочатку відкрийте збірку
cmd-needs-pick = Виберіть, із чим працює команда, і запустіть її ще раз
cmd-bench-off = Ця команда належить вимкненому верстаку. Увімкніть верстак у налаштуваннях
cmd-press-without-tool = Ця клавіша діє лише тоді, коли активний інструмент із цією кнопкою

## qymcad-tool: реєстр команд

registry-kind-bench = верстак
registry-kind-tool = інструмент
registry-kind-command = команда
registry-kind-action = дія
registry-kind-card = картка
registry-kind-panel = панель
registry-kind-path-switch = перемикач шляху
registry-kind-section = розділ
registry-kind-section-op = операція розділу
registry-kind-contract = контракт
registry-bench-refused = Верстак { $bench } не зареєстровано: { $why }
registry-bad-spec = В описі інструмента { $tool } є вада: { $why }
registry-duplicate = Двічі зареєстровано: { $what } { $code }
registry-foreign-id = Верстак { $bench } реєструє під назвою іншого верстака: { $what } { $code }
registry-two-reopeners = Кілька інструментів знову відкривають записи того самого виду: { $tools }. Це може робити лише один із них
registry-unknown-tool = Команда { $command } запускає інструмент { $tool }, якого в програмі немає
registry-missing-article = Статтю довідки { $article } названо, але в довідці її немає
registry-missing-word = Ключ { $key } показується, але в каталозі немає англійських слів для нього
registry-action-outside-area = Команда { $command } запускає дію { $action }, що лежить поза її верстаком
registry-section-on-cad = Верстак { $bench } належить самому САПР і не може мати власного розділу в документі
registry-contract-of-no-tool = Контракт задано для інструмента { $tool }, якого в програмі немає
registry-contract-gap = Контракт інструмента { $tool } неповний: { $why }
registry-grab-of-no-tool = Верстак { $bench } передає клацання у в'юпорті інструменту { $tool }, якого в програмі немає
registry-two-grabs = Верстак { $bench } називає два інструменти для того самого клацання у в'юпорті
registry-unknown-press = Команда { $command } натискає кнопку { $key }, якої немає в жодного інструмента її верстака
registry-downstream-of-no-tool = Контракт інструмента { $tool } називає { $downstream } інструментом наступного вузла, а його в програмі немає

## qymcad-tool: вади опису інструмента

tool-key-slot = слот
tool-key-field = поле
tool-key-mode = режим
tool-key-choice = варіант
tool-key-switch = перемикач
tool-key-press = кнопка
tool-key-handle = ручка
spec-duplicate-key = Двічі оголошено: { $what } { $key }
spec-unknown-key = Названо, але не оголошено: { $what } { $key }
spec-no-choices = У режиму { $key } немає варіантів
spec-default-not-a-choice = Типове значення режиму { $key } не є жодним із його варіантів
spec-kept-without-memory = Поле { $key } зберігає останнє значення, але інструмент нічого не пам'ятає між використаннями
spec-own-field-on-operation = Поле { $key } оголошує власний діапазон, але інструмент створює операцію, а діапазон належить операції
spec-op-field-without-operation = Поле { $key } називає значення операції, але інструмент не створює операції
spec-field-not-held = Поле { $key } називає значення, якого операція не має в жодному зі своїх варіантів
spec-field-of-other-kind = Поле { $key } називає значення операції іншого виду, ніж створює інструмент
spec-slot-takes-nothing = Слот { $key } нічого не бере: він не називає ні виду елементів, ні місця, ні рядка
spec-slot-of-none = Слот { $key } бере щонайбільше нуль елементів
spec-drag-without-handles = Інструмент застосовується перетягуванням, але не має ручки для перетягування, і жодне перетягування у в'юпорті його не запускає, тож він ніколи не застосується
spec-action-without-slots = Інструмент застосовується, коли його слоти заповнено, але жоден слот не обов'язковий, тож він застосувався б одразу, щойно його взято
spec-reopens-without-operation = Інструмент знову відкриває записи, але не створює операції, тож відкрите не можна було б змінити
spec-words-with-number = Текстове поле { $key } має число як типове значення; його текст береться під час запуску інструмента
spec-handle-on-words = Ручка керує текстовим полем { $key }, але перетягування дає довжину або кут, а не текст
spec-direction-on-arrow = Ручка { $key } — стрілка, що керує напрямком; напрямок повертають, а повертається лише кільце
# A fault of a tool spec: a handle driving each item of a field that is not given per item.
spec-items-of-one-field = Ручка керує кожним значенням поля { $key }, а воно задається один раз, не в кожного значення слота
spec-product-set-too-few = Інструмент, що створює один із кількох видів, називає щонайменше два види; один вид оголошують ним самим
spec-product-set-twice = Серед видів, які створює інструмент, один вид названо двічі
spec-product-set-nested = Види, які створює інструмент, містять інший набір видів

## qymcad-tool: прогалини контракту інструмента

contract-other-tool = Контракт написано для іншого інструмента
contract-no-wrong-picks = Інструмент бере вибір, але контракт не описує жодного хибного вибору
contract-no-typical = Поле { $key } не має типового значення в контракті
contract-typical-of-no-field = Контракт дає типове значення для { $key } — поля, якого в інструмента немає
contract-mode-of-no-mode = Контракт описує варіант режиму { $key }, якого в інструмента немає
contract-undo-not-one-step = Інструмент змінює документ, не створюючи рівно одного названого кроку скасування на кожне застосування
contract-node-not-reopened = Після повторного відкриття інструмент повертає вузол іншого виду або не повертає жодного
contract-view-tool-changes = Інструмент змінює лише вигляд або нічого, а контракт очікує, що документ зміниться
contract-no-upstream = Інструмент створює вузол, але контракт не описує зміни попереднього вузла
contract-no-dependency = Інструмент створює вузол, але контракт не описує наступного вузла, що від нього залежить
contract-skip-contradicted = Контракт пропускає перевірку з причини, яка для цього інструмента не діє
contract-switch-of-no-switch = Контракт описує перемикач { $key }, якого в інструмента немає
contract-no-words = Текстове поле { $key } не має тексту в контракті
contract-words-of-no-field = Контракт дає текст для { $key }, а це не текстове поле інструмента
contract-reopened-of-no-field = Контракт вводить значення { $key } у повторно відкритий запис, але інструмент не має такого поля або нічого не відкриває повторно
contract-press-of-no-press = Контракт натискає кнопку { $key }, якої на смузі інструмента немає
contract-item-of-no-field = Контракт дає значення для кожного елемента в { $key } — полі, що не бере значень для окремих елементів
contract-held-of-no-slot = Контракт заповнює слот { $key } клацаннями, а такого слота в інструмента немає
contract-sequence-without-slots = Контракт дає послідовність клацань інструменту без слотів, тож клацання нічого не бере
contract-mode-without-case = Вибір режиму { $key } не має випадку в контракті
contract-no-contexts = Інструмент змінює документ, а контракт не описує жодного оточення роботи
contract-no-curve-case = Інструмент бере криві ескізу, а контракт не описує випадку для кривої виду { $key }
contract-curve-of-no-slot = Контракт описує криву виду { $key }, а жоден слот інструмента не бере криві ескізу

## qymcad-value: коди (назви інструментів, команд, полів і верстаків)

code-empty = Код не може бути порожнім
code-bad-start = Код починається з малої латинської літери або цифри, а не з «{ $found }»
code-bad-char = Код містить лише малі латинські літери, цифри та дефіси; «{ $found }» до них не належить
code-too-long = Код має щонайбільше { $limit } символів
code-reserved = Код { $code } зарезервовано для самої програми. Виберіть інший

## qymcad-plugin-host: чому плагін не завантажено

plugin-refused-no-manifest = У теці немає manifest.ron, тож це не плагін
plugin-refused-twice = Інший плагін з ідентифікатором { $plugin } уже завантажено, тож цей пропущено. Видаліть одну з двох тек
plugin-refused-no-english = Плагін не містить англійських слів, а кожна мова повертається до англійської. Встановіть повну версію плагіна
plugin-refused-not-component = Файл плагіна не є компонентом WebAssembly. Встановіть версію плагіна, зроблену для цієї програми
plugin-refused-imports-unasked = Плагін викликає інтерфейси, яких його маніфест не просить: { $capabilities }
plugin-refused-imports-foreign = Плагінові потрібне те, чого ця програма не надає: { $imports }
plugin-refused-not-granted = Плагінові потрібні дозволи, яких не надано: { $capabilities }. Надайте їх у рядку плагіна в налаштуваннях або залиште плагін вимкненим
plugin-refused-imports-mismatched = Плагін зібрано для іншої форми інтерфейсу плагінів, ніж та версія, яку він називає. Встановіть версію плагіна, зроблену для цієї версії програми
plugin-refused-missing-exports = У плагіні немає того, що надає кожен плагін: запуску, інструментів і відповідей верстака
plugin-refused-start-faulted = Плагін зазнав збою під час запуску: { $fault }
plugin-refused-start-refused = Плагін відмовився запускатися: { $said }
plugin-start-refused-unreadable = Плагін відмовився запускатися, а його причину не вдалося прочитати
plugin-no-engine = На цьому комп'ютері плагіни не можуть працювати. Програма працює далі без них

## qymcad-plugin-host: маніфест

plugin-manifest-malformed = Маніфест не читається: рядок { $line }, стовпець { $column }: { $wrong }
plugin-manifest-bad-id = Ідентифікатор плагіна { $id } не має вигляду vendor.name з малих літер, цифр і дефісів
plugin-manifest-bad-version = Версія плагіна { $version } не має вигляду major.minor.patch, наприклад 1.2.0
plugin-manifest-api-not-served = Плагін зібрано для версії { $api } інтерфейсу плагінів; ця програма обслуговує { $served }. Встановіть версію плагіна, зроблену для цієї версії програми
plugin-manifest-bad-component = Шлях { $path } виходить за межі теки плагіна або не є відносним шляхом до файлу
plugin-manifest-bad-origin = Адреса { $origin } не має вигляду https://host або https://host:port
plugin-manifest-asked-twice = Маніфест двічі просить той самий дозвіл: { $capability }

## qymcad-plugin-host: що можна надати плагіну

plugin-may-read = Може читати документ
plugin-may-change = Може змінювати документ
plugin-may-show = Може показувати верстаки, команди, інструменти, панелі та картки
plugin-may-reach = Може звертатися до адрес в інтернеті, перелічених у його маніфесті
plugin-may-listen = Може приймати звернення з цього комп'ютера на портах, перелічених у його маніфесті
plugin-may-log = Може писати в журнал програми
plugin-may-word = Може перекладати свої повідомлення мовою інтерфейсу

## qymcad-plugin-host: як не вдався виклик працюючого плагіна

plugin-faulted = Плагін { $plugin }: { $fault }. Під час наступного виклику він запуститься заново
plugin-fault-out-of-time = Плагін не відповів на { $hook } вчасно, і його зупинено
plugin-fault-trap-unreachable = Плагін зупинився на власній помилці в { $hook }
plugin-fault-trap-out-of-bounds = Плагін аварійно завершився в { $hook }: він читав або писав поза своєю пам'яттю
plugin-fault-trap-stack = Плагін аварійно завершився в { $hook }: його стек переповнився
plugin-fault-trap-arithmetic = Плагін аварійно завершився в { $hook }: ділення на нуль або число поза діапазоном
plugin-fault-trap-other = Плагін аварійно завершився в { $hook }
plugin-fault-answer-state = Плагін відповів на { $hook } станом інструмента, який не читається
plugin-fault-answer-slot-value = Плагін відповів на { $hook } вибраним значенням, яке не читається
plugin-fault-answer-code = Плагін відповів на { $hook } назвою, яка неправильна або яку він ніколи не реєстрував
plugin-fault-answer-phrase = Плагін відповів на { $hook } повідомленням, частини якого не вкладаються одна в одну
plugin-fault-answer-request = Плагін відповів на { $hook } запитом, якого ця програма не виконує, або запитом, що називає записи не того виду
plugin-fault-answer-handle = Плагін відповів на { $hook } дескриптором, якого програма не видавала або якого вже немає
plugin-fault-no-instance = Плагін не вдалося запустити знову
plugin-still-thinking = Плагін { $plugin } ще працює над попередньою відповіддю. Дочекайтеся, поки він завершить
plugin-other-words = Повідомлення іншого плагіна
plugin-hook-unserved = Плагін цього не надає
plugin-state-unwritable = Стан інструмента не вдається передати плагіну
plugin-state-unreadable = Плагін не зміг прочитати стан свого інструмента
plugin-reopen-not-carried = У цій версії програми інструмент плагіна не може знову відкрити цей запис
plugin-door-timed-out = Плагін попросив документ, а вікно не відповіло вчасно. Запустіть команду ще раз

## qymcad-plugin-host: реєстрація верстаків, команд та інструментів

plugin-register-too-late = Плагін реєструє свої верстаки, команди та інструменти лише під час запуску
plugin-register-unreadable = Те, що плагін реєструє як { $code }, не читається
plugin-register-duplicate = { $code } зареєстровано двічі
plugin-register-unknown-bench = Верстак { $code } цей плагін не реєстрував
plugin-register-missing-icon = Піктограми { $icon } немає серед файлів плагіна
plugin-register-missing-article = Статті довідки { $article } немає серед файлів плагіна
plugin-register-needs-write = Інструмент { $tool } змінює документ, але плагіну не дозволено змінювати документ
plugin-register-unknown-tool = Команда запускає інструмент { $tool }, якого плагін не реєстрував
plugin-register-contract-not-carried = Ця версія програми не бере від плагіна контракт інструмента { $tool }

## qymcad-plugin-host: зміни документа плагіном

plugin-step-name = Від { $plugin }: { $step }
plugin-request-unreadable = Запит плагіна не читається
plugin-request-not-carried = Ця версія програми не виконує запит плагіна
plugin-write-in-hook = Плагін спробував змінити документ, відповідаючи на запитання; змінювати його можна лише з команди або дії
plugin-step-open = У плагіна вже відкрито крок, і він завершує його, перш ніж почати інший
plugin-step-name-unreadable = Назва кроку плагіна не читається
plugin-step-expired = Крок плагіна залишався відкритим надто довго, і його скасовано
plugin-step-moved = Документ змінився, поки крок плагіна був відкритий, тож крок скасовано
plugin-step-gone = Крок плагіна вже закрито

## qymcad-plugin-host: мережа

plugin-net-bad-url = Плагін запросив { $url }, а це не правильна адреса https
plugin-net-origin-not-asked = Плагін запросив { $origin }, якої його маніфест не перелічує
plugin-net-person-refused = Плагіну не дозволено звертатися до { $origin }. Дозволити це можна в рядку плагіна в налаштуваннях
plugin-net-too-big = Відповідь із мережі завелика для плагіна
plugin-net-timed-out = Мережа не відповіла вчасно. Перевірте з'єднання й спробуйте ще раз
plugin-net-failed = Не вдалося звернутися до { $origin }. Перевірте з'єднання й спробуйте ще раз
plugin-listen-port-not-asked = Плагін попросив приймати звернення на порту { $port }, якого його маніфест не перелічує
plugin-listen-not-carried = Ця версія програми не відкриває порт { $port } для плагінів

## qymcad-gpu: чому відеокарта не малює

gpu-no-adapter = Не знайшлося відеоадаптера, на якому можна намалювати це вікно. Найчастіше це означає, що драйвер відеокарти не встановлено або встановлений не працює. Встановіть або оновіть драйвер відеокарти
gpu-device-not-opened = Відеокарту не вдалося відкрити: { $driver }. Оновлення драйвера відеокарти може це виправити
gpu-samples-unsupported = Відеокарта не малює зі згладжуванням рівня { $samples }. Виберіть інший рівень згладжування в налаштуваннях
gpu-device-lost = Драйвер відеокарти забрав карту: { $driver }. Перезапустіть програму; якщо це повториться, оновіть драйвер відеокарти
gpu-device-destroyed = Відеокарта перестала малювати: { $driver }. Перезапустіть програму
gpu-out-of-memory = У відеокарти закінчилася пам'ять: { $driver }. Закрийте інші програми, що використовують карту, або сховайте частину моделі
gpu-call-refused = Відеокарта відхилила виклик малювання: { $driver }. Повідомте про це через Довідка -> Повідомити про проблему
gpu-driver-failed = Драйвер відеокарти зазнав збою: { $driver }. Оновлення драйвера відеокарти може це виправити

## qymcad-raster: чому знімок не зроблено

picture-empty = Знімок { $width } x { $height } пікселів порожній: обидві сторони мають бути більшими за нуль
picture-too-large = Знімок { $width } x { $height } пікселів завеликий: допустима кількість пікселів — щонайбільше { $most }
picture-pixels-mismatch = Знімку { $width } x { $height } пікселів передано пікселів: { $given }
picture-unreadable = Файл не є зображенням PNG, яке читає ця програма (байтів: { $bytes })
picture-not-written = Знімок { $width } x { $height } пікселів не вдалося записати як PNG
picture-nothing-shown = Нічого не показано, тож знімати нічого. Спочатку покажіть тіло
picture-unfinished = Малювання зупинилося на півдорозі, тож знімок не завершено. Спробуйте ще раз
picture-not-drawn = Ще не намальовано жодного кадру { $width } x { $height } пікселів, з якого можна зробити знімок
picture-card-lost = Відеокарта перестала малювати: вид тепер малює процесор. Щоб знову малювала карта, перезапустіть програму
window-card-lost = Відеокарта перестала відповідати, а на іншій вікно не відкривається. Програма завершила роботу. Незбережену роботу буде запропоновано під час наступного запуску
picture-card-faulted = Відеокарта зазнала збою під час малювання знімка. Спробуйте ще раз; якщо це повториться, оновіть драйвер відеокарти
free-words = { $text }

## qymcad-viewport: трійка осей біля куба навігації

viewport-axis-x = X
viewport-axis-y = Y
viewport-axis-z = Z

## qymcad-shell: панелі, картки та діалоги

shell-unknown-panel = Панелі { $panel } немає
shell-not-in-layout = Панель { $panel } стоїть у меню або посередині вікна, і її не можна перемістити, сховати чи змінити її розмір
shell-panel-pinned = Панель { $panel } залишається біля свого краю вікна
shell-panel-never-hidden = Панель { $panel } не можна сховати
shell-over-only-top-bottom = Поверх вигляду може стояти лише панель угорі або внизу; панель { $panel } стоїть збоку
shell-unknown-dialog = Діалогу { $dialog } немає
shell-contribution-taken = { $contribution } уже зареєстровано
shell-panel-taken = Панель { $panel } уже зареєстровано
shell-card-taken = Картку { $card } уже зареєстровано
shell-dialog-taken = Діалог { $dialog } уже зареєстровано

## qymcad-settings і qymcad-ui: налаштування

settings-language-follow = Як у системі

## qymcad-ui: поля, списки й довідка

field-comes-to = = { $value }{ $unit }
field-path-join = { $outer } -> { $inner }
frame-field-refused = { $field }: { $why }
field-step-down = Зменшити на один крок
field-step-up = Збільшити на один крок
words-list-more = і ще { $n }
help-list-number = { $number }.
help-picture-missing = Малюнок { $path } не вдається показати

## qymcad-words: з'єднання списку

list-join = { $head }, { $tail }

## qymcad-diag - the run journal, the crash report and the problem report

# A run journal file could not be written, set aside or cleared
diag-journal-not-written = Не вдалося записати журнал роботи. Перевірте, чи є на диску вільне місце.
# A crash report file could not be written
diag-report-not-written = Не вдалося записати звіт про збій. Перевірте, чи є на диску вільне місце.
# Report a problem: the folder for the gathered files could not be created
report-folder-not-made = Не вдалося створити теку для звіту.
# Report a problem: the ticked picture of the window was not gathered
report-missing-screenshot = Знімок вікна не додано.
# Report a problem: the ticked build and machine details were not gathered
report-missing-environment = Відомості про збірку та систему не додано.
# Report a problem: the ticked last crash file was not gathered
report-missing-crash = Останній файл збою не додано: його немає або його не вдалося прочитати.
# Report a problem: the ticked document was not gathered
report-missing-document = Документ не додано: його не збережено або його файл не вдалося прочитати.
# Report a problem: a file to attach could not be read
report-not-read = Не вдалося прочитати файл для вкладення.

## qymcad-fonts - a font file that was not taken

# A font file chosen by the person cannot be read
font-unreadable = Не вдалося прочитати файл шрифту { $path }. Перевірте, чи файл існує і чи програмі дозволено його читати.
# A font file past the size limit, sizes in whole megabytes
font-too-big = Файл { $path } займає { $megabytes } МБ, а файл шрифту може займати не більше { $limit } МБ. Виберіть файл шрифту.
# A file chosen as a font holds no font face
font-not-a-font = Файл { $path } не є шрифтом. Виберіть файл TTF, OTF або TTC.

## qymcad-home - the person's files and resources

# Saving over or removing a resource that is built into the program
home-built-in-kept = { $id } вбудовано в програму: його не можна змінити або видалити.
home-import-id-held = У вас уже є { $id }: перейменуйте або видаліть його й імпортуйте знову.
# Saving a resource whose content carries another id than the one asked
home-bytes-not-the-item = Вміст не належить до { $id }: у ньому записано інший ідентифікатор. Нічого не збережено.
# The reason inside a read, write or remove failure: the data is damaged
home-cause-damaged = файл пошкоджено
# The reason inside a read, write or remove failure: no permission
home-cause-denied = немає доступу
# The reason inside a read, write or remove failure: the name is taken
home-cause-exists = такий файл уже існує
# The reason inside a read, write or remove failure: no space left
home-cause-full = диск заповнено
# The reason inside a read, write or remove failure: nothing at the path
home-cause-not-found = файл або теку не знайдено
# The reason inside a read, write or remove failure: any other system error
home-cause-other = система відмовила
# The reason inside a read, write or remove failure: a read-only disk
home-cause-read-only = диск доступний лише для читання
# Saving a resource whose id cannot become a file name
home-id-not-a-name = { $id } не можна використати як назву файлу. Виберіть назву з літер і цифр.
# Writing a folder whose file name points outside it
home-name-leaves-folder = Назва { $name } веде за межі своєї теки. Використайте назву без .. і без скісної риски на початку.
# The system gives the program no per-user folder
home-no-folder = Система не виділила програмі теку для файлів користувача: налаштування й ресурси не збережуться.
# Every numbered name for a new file is taken
home-no-free-name = Вільної назви файлу не залишилося. Видаліть або перейменуйте старі копії та повторіть.
# Writing to a path that has no folder above it
home-no-parent = Шлях { $path } не має теки, куди можна записати. Виберіть шлях усередині теки.
# Removing a resource that is not among the person's own
home-no-such-resource = { $id } не знайдено.
# A program of the system (file manager, browser) could not be started
home-os-start-failed = Не вдалося запустити програму { $program }. Перевірте, чи її встановлено.
# Removing a resource whose file lies outside its folder
home-outside-folder = { $path } лежить поза текою ресурсів і не видаляється.
# A file or folder could not be read; the cause is one of the home-cause-* words
home-read-failed = Не вдалося прочитати { $path }: { $cause }.
# A file or folder could not be removed; the cause is one of the home-cause-* words
home-remove-failed = Не вдалося видалити { $path }: { $cause }.
# A resource past its size limit, the limit in whole kilobytes
home-too-big = { $path } більший за { $kilobytes } КБ і не читається.
# A file of a resource folder with an extension given to the kind by mistake (a theme zipped as .zip)
home-wrong-extension = { $path } не читається: файли цієї теки мають закінчуватися на { $wanted }.
# A resource folder holding more files than its kind allows
home-too-many-files = { $limit ->
    [one] У { $path } понад { $limit } файл, його не прочитано.
    [few] У { $path } понад { $limit } файли, його не прочитано.
    [many] У { $path } понад { $limit } файлів, його не прочитано.
   *[other] У { $path } понад { $limit } файлу, його не прочитано.
}
# A file or folder could not be written; the cause is one of the home-cause-* words
home-write-failed = Не вдалося записати { $path }: { $cause }.
# Saving a folder where the kind keeps a file, or a file where it keeps a folder
home-wrong-shape = { $id } має не той вигляд: замість файлу дано теку або замість теки файл.

## qymcad-icons - the manifest of an icon theme

# An icon theme manifest that is not RON text
icon-manifest-not-ron = Не вдалося прочитати маніфест набору: помилка в рядку { $line }, стовпці { $column }: { $wrong }.
# A required field of the manifest is empty; the field is its caption
icon-manifest-empty = Поле { $field } порожнє. Заповніть його.
# A field of the manifest past its length; the translation tag is empty for the manifest's own text
icon-manifest-too-long = { $limit ->
    [one] Поле { $field } (переклад { $locale }) довше за { $limit } символ. Скоротіть його.
    [few] Поле { $field } (переклад { $locale }) довше за { $limit } символи. Скоротіть його.
    [many] Поле { $field } (переклад { $locale }) довше за { $limit } символів. Скоротіть його.
   *[other] Поле { $field } (переклад { $locale }) довше за { $limit } символу. Скоротіть його.
}
# The theme id breaks its character rule
icon-manifest-id-characters = Ідентифікатор набору може містити лише малі латинські літери, цифри, дефіси й підкреслення і має починатися й закінчуватися літерою або цифрою.
# A one-line field of the manifest carries a line break or a control character
icon-manifest-control-characters = Поле { $field } (переклад { $locale }) містить перенесення рядка або керівний символ. Видаліть його.
# A field of the manifest stacks combining marks over one letter
icon-manifest-stacked-marks = У полі { $field } (переклад { $locale }) над однією літерою стоїть кілька діакритичних знаків. Видаліть зайві.
# The manifest carries more translations than allowed
icon-manifest-too-many-translations = { $limit ->
    [one] У маніфесті понад { $limit } переклад. Видаліть зайві.
    [few] У маніфесті понад { $limit } переклади. Видаліть зайві.
    [many] У маніфесті понад { $limit } перекладів. Видаліть зайві.
   *[other] У маніфесті понад { $limit } перекладу. Видаліть зайві.
}
# A translation of the manifest is keyed by something that is not a language tag
icon-manifest-bad-locale = { $tag } не є кодом мови. Вкажіть код на зразок en або pt-BR.
# The manifest could not be turned into text
icon-manifest-not-written = Не вдалося записати маніфест набору.

## qymcad-icons - an SVG file of an icon theme that is refused

# The viewBox is not four numbers
icon-svg-bad-viewbox = Рядок { $line }, стовпець { $column }: viewBox не складається з чотирьох чисел.
# A DOCTYPE or an entity declaration
icon-svg-doctype = Рядок { $line }, стовпець { $column }: DOCTYPE і оголошення сутностей не допускаються.
# An attribute of an editor's metadata
icon-svg-editor-attribute = Рядок { $line }, стовпець { $column }: атрибут редактора { $name } не допускається. Збережіть файл як простий SVG.
# A namespace of an editor's metadata
icon-svg-editor-namespace = Рядок { $line }, стовпець { $column }: простір імен редактора { $name } не допускається. Збережіть файл як простий SVG.
# A viewBox without a positive width and height
icon-svg-empty-viewbox = Рядок { $line }, стовпець { $column }: viewBox не має додатних ширини й висоти.
# An event handler attribute such as onclick
icon-svg-event-handler = Рядок { $line }, стовпець { $column }: обробник подій { $name } не допускається.
# A CSS @import or url() that reaches outside the file
icon-svg-external-css = Рядок { $line }, стовпець { $column }: стиль завантажує щось поза файлом (@import або url()); це не допускається.
# A reference outside the file
icon-svg-external-reference = Рядок { $line }, стовпець { $column }: посилання веде за межі файлу; допускається лише посилання всередині нього, наприклад #shape.
# An element the policy forbids (script, foreign object, editor metadata)
icon-svg-forbidden-element = Рядок { $line }, стовпець { $column }: елемент { $name } не допускається.
# No svg root element
icon-svg-missing-root = Рядок { $line }, стовпець { $column }: немає кореневого елемента svg.
# No viewBox on the root
icon-svg-missing-viewbox = Рядок { $line }, стовпець { $column }: кореневий елемент не має viewBox.
# More than one root element
icon-svg-multiple-roots = Рядок { $line }, стовпець { $column }: у файлі більше одного кореневого елемента.
# The cleaner cannot make the file pass
icon-svg-needs-manual-repair = Рядок { $line }, стовпець { $column }: файл не можна очистити автоматично. Виправте його в редакторі SVG.
# An icon whose viewBox is not square
icon-svg-not-square = Рядок { $line }, стовпець { $column }: viewBox іконки має бути квадратним.
# A file that is not UTF-8 text
icon-svg-not-utf8 = Рядок { $line }, стовпець { $column }: файл не є текстом UTF-8.
# Text that is not well-formed XML
icon-svg-not-xml = Рядок { $line }, стовпець { $column }: текст не є правильним XML.
# A NUL byte in the file
icon-svg-nul-byte = Рядок { $line }, стовпець { $column }: у файлі є байт NUL, якого не буває в тексті SVG.
# Text, CDATA or a reference outside the root element
icon-svg-outside-root = Рядок { $line }, стовпець { $column }: вміст стоїть поза кореневим елементом.
# A processing instruction
icon-svg-processing-instruction = Рядок { $line }, стовпець { $column }: інструкції обробки не допускаються.
# An embedded raster image
icon-svg-raster-image = Рядок { $line }, стовпець { $column }: вбудоване растрове зображення не допускається; намалюйте іконку векторними фігурами.
# The root element is another element
icon-svg-root-not-svg = Рядок { $line }, стовпець { $column }: кореневий елемент { $name }, а не svg.
# A javascript: address
icon-svg-script = Рядок { $line }, стовпець { $column }: адреса javascript: не допускається.
icon-file-too-big = Файл більший, ніж може бути іконка.
icon-file-not-text = Файл не текстовий.
# A colour variable not written --name
icon-svg-token-not-dashed = Рядок { $line }, стовпець { $column }: колірна змінна має бути записана як --name.
# A var( without its closing parenthesis
icon-svg-token-unclosed = Рядок { $line }, стовпець { $column }: var( не має закривної дужки.
# A colour token without a fallback colour
icon-svg-token-without-fallback = Рядок { $line }, стовпець { $column }: колірний токен не має запасного кольору. Запишіть var(--name, #rrggbb).
# var() nested deeper than ten levels
icon-svg-tokens-too-deep = Рядок { $line }, стовпець { $column }: var() вкладено глибше за десять рівнів.
# An SVG file past the size of its use, the limit in bytes
icon-svg-too-big = { $limit ->
    [one] Рядок { $line }, стовпець { $column }: файл більший за { $limit } байт.
    [few] Рядок { $line }, стовпець { $column }: файл більший за { $limit } байти.
    [many] Рядок { $line }, стовпець { $column }: файл більший за { $limit } байтів.
   *[other] Рядок { $line }, стовпець { $column }: файл більший за { $limit } байта.
}
# The root element is not closed
icon-svg-unclosed-root = Рядок { $line }, стовпець { $column }: кореневий елемент не закрито.
# An entity that is neither one of the five XML ones nor a character reference
icon-svg-undeclared-entity = Рядок { $line }, стовпець { $column }: неоголошена сутність; допускаються лише п'ять сутностей XML і посилання на символи.
# A closing tag with nothing open
icon-svg-unexpected-close = Рядок { $line }, стовпець { $column }: закривний тег нічого не закриває.
# A colour token the program does not have
icon-svg-unknown-token = Рядок { $line }, стовпець { $column }: у програмі немає колірного токена { $name }.
# An xml:base attribute
icon-svg-xml-base = Рядок { $line }, стовпець { $column }: атрибут xml:base не допускається.

## qymcad-icons - an icon theme package or folder that is refused

# A file of a theme package that inflates far past its packed size
icon-theme-bomb = Файл { $path } у пакеті розпаковується в багато разів більшим, ніж займає в стиснутому вигляді. Пакет не відкрито.
# A file of a theme package larger than any file a theme carries
icon-theme-file-too-big = Файл { $path } у пакеті завеликий для набору іконок.
# A folder of an icon theme could not be read
icon-theme-folder-not-read = Не вдалося прочитати теку набору іконок.
# The manifest.ron of a theme is not UTF-8 text
icon-theme-manifest-not-text = Файл manifest.ron набору не є текстом UTF-8.
# The manifest.ron of a theme is larger than any manifest
icon-theme-manifest-too-big = Файл manifest.ron набору завеликий.
# A theme without its manifest.ron
icon-theme-no-manifest = У наборі немає файлу manifest.ron.
# A theme package could not be written
icon-theme-not-written = Не вдалося записати пакет набору іконок.
# A file taken for a theme package whose archive cannot be read
icon-theme-not-zip = Файл не є пакетом набору іконок: його архів не читається.
# A theme package larger than any package
icon-theme-too-big = Пакет набору іконок завеликий.
# A theme package with more files than any theme
icon-theme-too-many-files = У пакеті більше файлів, ніж може бути в наборі іконок.
# All files of a theme package together unpack past the limit
icon-theme-unpacked-too-big = Файли пакета разом розпаковуються в більший обсяг, ніж допустимо для набору іконок.
# A path in a theme package that climbs out of the theme or is absolute
icon-theme-unsafe-path = У пакеті є шлях { $path }, що веде за межі набору. Пакет не відкрито.

## qymcad-jobs - background work and its end

# The name of a background job: saving a copy for recovery
job-kind-autosave = Автозбереження
# The name of a background job: writing a file of another format
job-kind-export = Експорт
# The name of a background job: reading a file of another format
job-kind-import = Імпорт
# The name of a background job: checking placed bodies for interference
job-kind-interference = Перевірка перетинів
# The name of a background job: opening a project file
job-kind-load = Відкриття
# The name of a background job: one long calculation
job-kind-question = Розрахунок
# The name of a background job: loading the exact shapes of imported bodies after an open
job-kind-raise-imports = Завантаження імпортованих тіл
# The name of a background job: rebuilding the bodies and placements
job-kind-rebuild = Перебудова
# The name of a background job: recognising the faces of a mesh for a preview
job-kind-recognise = Розпізнавання граней
# The name of a background job: saving the project
job-kind-save = Збереження
# The name of a background job: building the preview of the command in hand
job-kind-trial = Попередній перегляд
# The name of a background job: looking for and removing the autosaves the program keeps
job-kind-upkeep = Прибирання своїх файлів
# A job that never ran: the program was closing
job-not-run = { $job }: не запущено, програма завершує роботу.
# A stop asked for a job that is no longer running
job-not-running = Це завдання вже не виконується.
# A stop asked for a job that is all or nothing
job-not-stoppable = { $job }: не можна зупинити на півдорозі. Дочекайтеся завершення.
# A job ended with an internal error
job-panicked = { $job }: завершилося внутрішньою помилкою. Збережіть документ під новою назвою й повідомте про проблему.
# A job stopped at the person's request
job-stopped = { $job }: зупинено.

## qymcad-library - parts library and templates

# A category file of the parts library that does not read
library-category-broken = Не вдалося прочитати файл категорії бібліотеки.
# A library category given without its folder
library-category-unnamed = Категорії бібліотеки потрібна власна тека.
# A file put into the parts library that is not a QymCAD document
library-not-a-bundle = Файл не є документом QymCAD і не може увійти до бібліотеки.
# A library part without a name or a category
library-part-unnamed = Виріб бібліотеки не має назви чи категорії. Введіть назву й виберіть категорію.
# A file taken for a template that is not a QymCAD document
template-not-a-document = Файл не є документом QymCAD і не може бути шаблоном.
# A template without a name
template-unnamed = Шаблон не має назви. Введіть назву шаблону.

## qymcad-scheme - a colour scheme file or change that is refused

# Changing a built-in colour scheme
scheme-built-in-is-fixed = Вбудовану колірну схему не можна змінити. Зробіть копію та змініть її.
# A colour scheme given a blank name
scheme-name-empty = Назва схеми порожня. Введіть назву.
# Every numbered copy name of a colour scheme is taken
scheme-no-free-id = Для нової копії схеми не залишилося вільної назви. Видаліть старі копії та повторіть.
# A colour scheme file with neither an id nor a name
scheme-no-id-nor-name = У файлі схеми немає ні ідентифікатора, ні назви.
# A folder given where a colour scheme is one file
scheme-not-a-file = Колірна схема зберігається одним файлом, а не текою.
# A colour scheme file that is not RON text
scheme-not-ron = Не вдалося прочитати файл схеми: помилка в рядку { $line }, стовпці { $column }: { $wrong }.
# A colour scheme file that is not text
scheme-not-text = Файл схеми не є текстом.
# A colour scheme could not be turned into text
scheme-not-written = Не вдалося записати колірну схему.
# A shading number of a scheme outside 0..1; the number is named by its caption
scheme-shading-out-of-range = Значення «{ $what }» має бути від 0 до 1.
# A colour scheme file past the size limit, the limit in bytes
scheme-too-big = { $limit ->
    [one] Файл схеми більший за { $limit } байт.
    [few] Файл схеми більший за { $limit } байти.
    [many] Файл схеми більший за { $limit } байтів.
   *[other] Файл схеми більший за { $limit } байта.
}
# A colour name in a scheme file the program does not know
scheme-unknown-colour = У програмі немає кольору { $name }. Перевірте написання.

## qymcad-settings - choices, the settings file and refused changes

# Binding a key to an action no row declares
hotkeys-no-such-action = Немає дії { $action }, якій можна призначити клавішу.
# Settings, autosave interval: the value zero
settings-autosave-off = Вимкнено
# Settings, where the buttons of the bar stand
settings-bar-align-centre = Посередині
# Settings, where the buttons of the bar stand
settings-bar-align-end = У кінці
# Settings, where the buttons of the bar stand
settings-bar-align-start = На початку
# Settings, lines of buttons in the bar
settings-bar-lines-one = Один
# Settings, lines of buttons in the bar
settings-bar-lines-two = Два
# A settings file that does not read and could not be moved aside; factory settings are used
settings-file-broken = Файл налаштувань { $path } пошкоджено, і його не вдалося перенести до { $aside }. Використовуються заводські налаштування.
# A settings file that does not read, moved aside; factory settings are used
settings-file-put-aside = Файл налаштувань { $path } було пошкоджено й перенесено до { $aside }. Використовуються заводські налаштування.
# Settings, antialiasing samples
settings-msaa-eight = 8x
# Settings, antialiasing samples
settings-msaa-four = 4x
# Settings, antialiasing samples
settings-msaa-two = 2x
# A change of a setting the program does not have
settings-no-such-row = Такого налаштування немає.
settings-row-not-a-code = Налаштування { $name } названо так, що його не прочитає жоден інструмент.
# The settings could not be turned into text for their file
settings-not-written = Не вдалося записати налаштування до { $path }.
# Load from a file: the file is not a settings profile
settings-profile-broken = Файл { $path } не є профілем налаштувань. Виберіть файл, записаний командою «Зберегти у файл».
# Load from a file: the file is larger than any settings profile
settings-profile-too-big = Файл { $path } завеликий для профілю налаштувань.
# A change of a choice setting to a choice it does not have
settings-unknown-choice = Це налаштування не має варіанта { $code }.
# A number outside the range of its setting; the reason says the range
settings-value-refused = Значення «{ $setting }» не прийнято: { $why }
# A stored number outside its range, put back to the factory value at load
settings-value-reset = Збережене значення «{ $setting }» вийшло за допустимі межі й скинуто до заводського.
# A change of a setting with a value of another kind
settings-wrong-kind = Це налаштування не приймає значення такого виду.

## qymcad-threads - the threads of a calculation

# One item of a parallel calculation ended with an internal error; items counted from 1
threads-item-panicked = Елемент { $index } розрахунку завершився внутрішньою помилкою.
# One item of a parallel calculation got no answer; items counted from 1
threads-item-unanswered = Елемент { $index } розрахунку залишився без відповіді.
# No thread of a calculation could be started
threads-no-thread-started = Програмі не вдалося запустити потоки для розрахунку (запитано: { $count }). Закрийте інші програми, щоб звільнити пам'ять, і повторіть.

## qymcad-update - why the update check got no answer

# The update site answered with an error status
update-failure-http = Сайт оновлень відповів помилкою { $status }. Повторіть пізніше.
# The thread of the update check could not be started
update-failure-no-thread = Не вдалося запустити перевірку оновлень. Закрийте інші програми, щоб звільнити пам'ять, і повторіть.
# An install that cannot ask for updates itself (a sandbox without network)
update-failure-not-in-this-install = Ця інсталяція не може сама перевірити оновлення. Оновлюйте програму тим самим способом, яким її встановлено.
# The update site answered with something other than the release record
update-failure-not-our-record = Сайт оновлень дав неочікувану відповідь. Повторіть пізніше.
# The update site did not answer within the time allowed
update-failure-timeout = Сайт оновлень не відповів вчасно. Перевірте підключення до мережі та повторіть.
# The answer of the update site was longer than any release record
update-failure-too-big = Сайт оновлень надіслав забагато даних. Повторіть пізніше.
# No network, an address that does not resolve, or a refused connection
update-failure-unreachable = Не вдалося зв'язатися із сайтом оновлень. Перевірте підключення до мережі.

## qymcad-view - the names of standard views

# View cube and status line: a view from a corner of the cube
view-corner = Вид з кута
# View cube and status line: a view from an edge of the cube
view-edge = Вид з ребра
# View cube and status line: the home view
view-home = Початковий вид
