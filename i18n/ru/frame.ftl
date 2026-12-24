### Рамка программы: хозяин инструментов, реестр команд, плагины, рисование вида, оболочка панелей, настройки и
### общие поля. Подстановки { $name } несут данные программы — их не трогать.

## qymcad-tool: что говорит хозяин инструментов

tool-pick-not-taken = Инструмент не берёт то, что щёлкнуто. Щёлкните то, что просит полоса инструмента
tool-slot-full = { $count ->
    [one] Выбран { $count } элемент — столько, сколько берёт инструмент. Щёлкните выбранный элемент, чтобы снять его, и выберите другой
    [few] Выбрано { $count } элемента — столько, сколько берёт инструмент. Щёлкните выбранный элемент, чтобы снять его, и выберите другой
   *[many] Выбрано { $count } элементов — столько, сколько берёт инструмент. Щёлкните выбранный элемент, чтобы снять его, и выберите другой
}
tool-no-such-item = { $count ->
    [0] Пока ничего не выбрано, и значению не к чему относиться. Сначала выберите элементы
    [one] Выбран только { $count } элемент, и значению не к чему относиться
    [few] Выбрано только { $count } элемента, и значению не к чему относиться
   *[many] Выбрано только { $count } элементов, и значению не к чему относиться
}
tool-wants-value = Введите значение: { $field }
tool-nothing-to-apply = Этот инструмент только измеряет: применять нечего. Esc закрывает его
tool-nothing-changed = Ничего не изменилось: значения те же, что были
tool-session-busy = Документ ещё открывается. Примените снова, когда он откроется
tool-applying = Предыдущее применение ещё идёт. Дождитесь, пока оно закончится
tool-not-registered = Запрошенного инструмента в программе нет. Сообщите об этом через Справка -> Сообщить о проблеме
tool-product-mismatch = Инструмент выдал результат не того типа, который он объявляет. Сообщите об этом через Справка -> Сообщить о проблеме
tool-unknown-key = Инструменту передан ключ { $key }, которого он не объявляет. Сообщите об этом через Справка -> Сообщить о проблеме
tool-no-section = Верстак, к которому относится запрос, выключен или не установлен
tool-registered-twice = { $count ->
    [one] { $count } инструмент зарегистрирован дважды под одним именем
    [few] { $count } инструмента зарегистрированы дважды под одним именем
   *[many] { $count } инструментов зарегистрированы дважды под одним именем
}
name-set-numbered = { $name }: набор { $n } ({ $count })
name-numbered = { $name } ({ $n })

## qymcad-tool: команды

cmd-unknown = Такой команды в программе нет. Сообщите об этом через Справка -> Сообщить о проблеме
cmd-needs-sketch = Команда работает в открытом эскизе. Сначала откройте эскиз
cmd-needs-part = Команда работает в детали. Сначала откройте деталь
cmd-needs-assembly = Команда работает в сборке. Сначала откройте сборку
cmd-needs-pick = Выберите то, к чему применяется команда, и запустите её снова
cmd-bench-off = Команда принадлежит выключенному верстаку. Включите верстак в настройках
cmd-press-without-tool = Эта клавиша действует, только пока взят инструмент с такой кнопкой

## qymcad-tool: реестр команд

registry-kind-bench = верстак
registry-kind-tool = инструмент
registry-kind-command = команда
registry-kind-action = действие
registry-kind-card = карточка
registry-kind-panel = панель
registry-kind-path-switch = переключатель строки пути
registry-kind-section = раздел
registry-kind-section-op = операция раздела
registry-kind-contract = контракт
registry-bench-refused = Верстак { $bench } не зарегистрирован: { $why }
registry-bad-spec = В описании инструмента { $tool } ошибка: { $why }
registry-duplicate = Зарегистрировано дважды: { $what } { $code }
registry-foreign-id = Верстак { $bench } регистрирует под именем другого верстака: { $what } { $code }
registry-two-reopeners = Один и тот же тип записей открывают заново несколько инструментов: { $tools }. Так может только один из них
registry-unknown-tool = Команда { $command } запускает инструмент { $tool }, которого в программе нет
registry-missing-article = Статья справки { $article } названа, но в справке её нет
registry-missing-word = Ключ { $key } выводится на экран, но в каталоге нет его английского текста
registry-action-outside-area = Команда { $command } запускает действие { $action }, которое лежит вне её верстака
registry-section-on-cad = Верстак { $bench } — часть самого САПР и не может держать в документе свой раздел
registry-contract-of-no-tool = Контракт задан для инструмента { $tool }, которого в программе нет
registry-contract-gap = Контракт инструмента { $tool } неполон: { $why }
registry-grab-of-no-tool = Верстак { $bench } передаёт щелчок в виде инструменту { $tool }, которого в программе нет
registry-two-grabs = Верстак { $bench } называет два инструмента для одного и того же щелчка в виде
registry-unknown-press = Команда { $command } нажимает кнопку { $key }, которой нет ни у одного инструмента её верстака
registry-downstream-of-no-tool = Контракт инструмента { $tool } называет { $downstream } инструментом следующего узла, а его в программе нет

## qymcad-tool: ошибки описания инструмента

tool-key-slot = ячейка выбора
tool-key-field = поле
tool-key-mode = режим
tool-key-choice = вариант
tool-key-switch = переключатель
tool-key-press = кнопка
tool-key-handle = ручка
spec-duplicate-key = Объявлено дважды: { $what } { $key }
spec-unknown-key = Названо, но не объявлено: { $what } { $key }
spec-no-choices = У режима { $key } нет вариантов
spec-default-not-a-choice = Значение режима { $key } по умолчанию не входит в его варианты
spec-kept-without-memory = Поле { $key } помнит последнее значение, но инструмент ничего не хранит между запусками
spec-own-field-on-operation = Поле { $key } объявляет свой диапазон, но инструмент создаёт операцию, и диапазон принадлежит операции
spec-op-field-without-operation = Поле { $key } называет значение операции, но инструмент не создаёт операцию
spec-field-not-held = Поле { $key } называет значение, которого операция не держит ни в одном из своих вариантов
spec-field-of-other-kind = Поле { $key } называет значение операции другого типа, чем та, что создаёт инструмент
spec-slot-takes-nothing = Ячейка выбора { $key } ничего не берёт: она не называет ни типа элементов, ни места, ни строки
spec-slot-of-none = Ячейка выбора { $key } берёт не больше нуля элементов
spec-drag-without-handles = Инструмент применяется перетаскиванием, но у него нет ручки, за которую тянуть, и никакое перетаскивание в виде его не запускает — он не применится никогда
spec-action-without-slots = Инструмент применяется, когда заполнены его ячейки выбора, но ни одна из них не обязательна — он применился бы сразу, как только взят
spec-reopens-without-operation = Инструмент открывает записи заново, но не создаёт операцию — открытое им нельзя было бы изменить
spec-words-with-number = У текстового поля { $key } значение по умолчанию — число; его текст берётся при запуске инструмента
spec-handle-on-words = Ручка ведёт текстовое поле { $key }, но перетаскивание даёт длину или угол, а не текст
spec-direction-on-arrow = Ручка { $key } — стрелка, ведущая направление; направление поворачивают, а поворачивает только кольцо
# A fault of a tool spec: a handle driving each item of a field that is not given per item.
spec-items-of-one-field = Ручка ведёт каждое значение поля { $key }, а оно задаётся один раз, не у каждого значения слота
spec-product-set-too-few = Инструмент, создающий один из нескольких типов, называет хотя бы два типа; один тип объявляется сам по себе
spec-product-set-twice = Среди типов, которые создаёт инструмент, один назван дважды
spec-product-set-nested = Типы, которые создаёт инструмент, содержат ещё один набор типов

## qymcad-tool: пробелы контракта инструмента

contract-other-tool = Контракт написан для другого инструмента
contract-no-wrong-picks = Инструмент берёт выбор, но контракт не описывает ни одного неверного выбора
contract-no-typical = У поля { $key } в контракте нет типичного значения
contract-typical-of-no-field = Контракт даёт типичное значение для { $key }, а такого поля у инструмента нет
contract-mode-of-no-mode = Контракт описывает вариант режима { $key }, которого у инструмента нет
contract-undo-not-one-step = Инструмент меняет документ не ровно одним именованным шагом отмены на каждое применение
contract-node-not-reopened = Открытый заново, инструмент возвращает узел другого типа или не возвращает никакого
contract-view-tool-changes = Инструмент меняет только вид или ничего, а контракт ждёт изменения документа
contract-no-upstream = Инструмент создаёт узел, но контракт не описывает изменения предыдущего узла
contract-no-dependency = Инструмент создаёт узел, но контракт не описывает последующего узла, который от него зависит
contract-skip-contradicted = Контракт пропускает проверку по причине, которая к этому инструменту не относится
contract-switch-of-no-switch = Контракт описывает переключатель { $key }, которого у инструмента нет
contract-no-words = У текстового поля { $key } в контракте нет текста
contract-words-of-no-field = Контракт даёт текст для { $key }, а это не текстовое поле инструмента
contract-reopened-of-no-field = Контракт вводит значение { $key } в открытую заново запись, но у инструмента нет такого поля или он ничего не открывает заново
contract-press-of-no-press = Контракт нажимает кнопку { $key }, которой нет на полосе инструмента
contract-item-of-no-field = Контракт даёт значение для каждого элемента в { $key }, а это поле не берёт значений по элементам
contract-held-of-no-slot = Контракт заполняет щелчками ячейку выбора { $key }, а у инструмента такой ячейки нет
contract-sequence-without-slots = Контракт даёт ряд щелчков инструменту без ячеек выбора — щелчок ничего не берёт
contract-mode-without-case = У выбора режима { $key } нет случая в контракте
contract-no-contexts = Инструмент меняет документ, а контракт не описывает ни одного окружения работы
contract-no-curve-case = Инструмент берёт кривые эскиза, а контракт не описывает случая для кривой вида { $key }
contract-curve-of-no-slot = Контракт описывает кривую вида { $key }, а ни одна ячейка выбора инструмента не берёт кривые эскиза

## qymcad-value: коды (имена инструментов, команд, полей и верстаков)

code-empty = Код не может быть пустым
code-bad-start = Код начинается со строчной латинской буквы или цифры, а не с «{ $found }»
code-bad-char = Код состоит только из строчных латинских букв, цифр и дефисов; «{ $found }» среди них нет
code-too-long = Код длиной не больше { $limit } знаков
code-reserved = Код { $code } закреплён за самой программой. Выберите другой

## qymcad-plugin-host: почему плагин не загружен

plugin-refused-no-manifest = В папке нет manifest.ron, значит, это не плагин
plugin-refused-twice = Плагин с идентификатором { $plugin } уже загружен, этот пропущен. Удалите одну из двух папок
plugin-refused-no-english = Плагин не принёс английских слов, а на английский опирается каждый язык. Установите полную версию плагина
plugin-refused-not-component = Файл плагина не является компонентом WebAssembly. Установите версию плагина, сделанную для этой программы
plugin-refused-imports-unasked = Плагин обращается к интерфейсам, которых его манифест не просит: { $capabilities }
plugin-refused-imports-foreign = Плагину нужно то, чего эта программа не даёт: { $imports }
plugin-refused-not-granted = Плагину нужны разрешения, которые не выданы: { $capabilities }. Выдайте их в строке плагина в настройках или оставьте плагин выключенным
plugin-refused-imports-mismatched = Плагин собран под другой вид интерфейса плагинов, чем названная им версия. Установите версию плагина, сделанную для этой версии программы
plugin-refused-missing-exports = У плагина нет того, что даёт каждый плагин: запуска, инструментов и ответов верстака
plugin-refused-start-faulted = Плагин сбился при запуске: { $fault }
plugin-refused-start-refused = Плагин отказался запускаться: { $said }
plugin-start-refused-unreadable = Плагин отказался запускаться, а его причину прочитать не удалось
plugin-no-engine = Плагины на этом компьютере работать не могут. Программа работает дальше без них

## qymcad-plugin-host: манифест

plugin-manifest-malformed = Манифест не читается: строка { $line }, столбец { $column }: { $wrong }
plugin-manifest-bad-id = Идентификатор плагина { $id } не имеет вида поставщик.имя из строчных латинских букв, цифр и дефисов
plugin-manifest-bad-version = Версия плагина { $version } не имеет вида старшая.младшая.исправление, например 1.2.0
plugin-manifest-api-not-served = Плагин собран под версию { $api } интерфейса плагинов, а эта программа даёт { $served }. Установите версию плагина, сделанную для этой версии программы
plugin-manifest-bad-component = Путь { $path } выходит из папки плагина или не является относительным путём к файлу
plugin-manifest-bad-origin = Адрес { $origin } не имеет вида https://узел или https://узел:порт
plugin-manifest-asked-twice = Манифест дважды просит одно и то же разрешение: { $capability }

## qymcad-plugin-host: что можно разрешить плагину

plugin-may-read = Читать документ
plugin-may-change = Менять документ
plugin-may-show = Показывать верстаки, команды, инструменты, панели и карточки
plugin-may-reach = Обращаться к адресам в интернете, перечисленным в его манифесте
plugin-may-listen = Принимать обращения с этого компьютера на порты, перечисленные в его манифесте
plugin-may-log = Писать в журнал программы
plugin-may-word = Выводить свои сообщения на языке интерфейса

## qymcad-plugin-host: как сорвался вызов работающего плагина

plugin-faulted = Плагин { $plugin }: { $fault }. При следующем вызове он запустится заново
plugin-fault-out-of-time = Плагин не ответил на { $hook } вовремя и остановлен
plugin-fault-trap-unreachable = Плагин остановился на собственной ошибке в { $hook }
plugin-fault-trap-out-of-bounds = Плагин упал в { $hook }: читал или писал за пределами своей памяти
plugin-fault-trap-stack = Плагин упал в { $hook }: переполнился его стек
plugin-fault-trap-arithmetic = Плагин упал в { $hook }: деление на ноль или число вне диапазона
plugin-fault-trap-other = Плагин упал в { $hook }
plugin-fault-answer-state = Плагин ответил на { $hook } состоянием инструмента, которое не читается
plugin-fault-answer-slot-value = Плагин ответил на { $hook } выбранным значением, которое не читается
plugin-fault-answer-code = Плагин ответил на { $hook } неверным именем или именем, которого он не регистрировал
plugin-fault-answer-phrase = Плагин ответил на { $hook } сообщением, части которого не вкладываются друг в друга
plugin-fault-answer-request = Плагин ответил на { $hook } запросом, которого эта программа не передаёт, или запросом, называющим записи не того типа
plugin-fault-answer-handle = Плагин ответил на { $hook } ссылкой, которой программа не выдавала или которой уже нет
plugin-fault-no-instance = Плагин не удалось запустить заново
plugin-still-thinking = Плагин { $plugin } ещё готовит предыдущий ответ. Дождитесь, пока он закончит
plugin-other-words = Сообщение другого плагина
plugin-hook-unserved = Плагин этого не предоставляет
plugin-state-unwritable = Состояние инструмента не удаётся передать плагину
plugin-state-unreadable = Плагин не смог прочитать состояние своего инструмента
plugin-reopen-not-carried = В этой версии программы инструмент плагина не может открыть эту запись заново
plugin-door-timed-out = Плагин запросил документ, а окно не ответило вовремя. Запустите команду снова

## qymcad-plugin-host: регистрация верстаков, команд и инструментов

plugin-register-too-late = Плагин регистрирует свои верстаки, команды и инструменты только при запуске
plugin-register-unreadable = То, что плагин регистрирует как { $code }, не читается
plugin-register-duplicate = Зарегистрировано дважды: { $code }
plugin-register-unknown-bench = Верстак { $code } этим плагином не зарегистрирован
plugin-register-missing-icon = Значка { $icon } нет среди файлов плагина
plugin-register-missing-article = Статьи справки { $article } нет среди файлов плагина
plugin-register-needs-write = Инструмент { $tool } меняет документ, а плагину менять документ не разрешено
plugin-register-unknown-tool = Команда запускает инструмент { $tool }, которого плагин не регистрировал
plugin-register-contract-not-carried = Эта версия программы не принимает от плагина контракт инструмента { $tool }

## qymcad-plugin-host: изменения документа плагином

plugin-step-name = От { $plugin }: { $step }
plugin-request-unreadable = Запрос плагина не читается
plugin-request-not-carried = Эта версия программы не передаёт такой запрос плагина
plugin-write-in-hook = Плагин пытался изменить документ, отвечая на вопрос; менять его можно только из команды или действия
plugin-step-open = У плагина уже открыт шаг: он заканчивает его, прежде чем начать другой
plugin-step-name-unreadable = Имя шага плагина не читается
plugin-step-expired = Шаг плагина был открыт слишком долго и отменён
plugin-step-moved = Документ изменился, пока шаг плагина был открыт, поэтому шаг отменён
plugin-step-gone = Шаг плагина уже закрыт

## qymcad-plugin-host: сеть

plugin-net-bad-url = Плагин запросил { $url }, а это не верный адрес https
plugin-net-origin-not-asked = Плагин запросил { $origin }, которого нет в его манифесте
plugin-net-person-refused = Плагину не разрешено обращаться к { $origin }. Разрешить можно в строке плагина в настройках
plugin-net-too-big = Ответ из сети слишком велик для плагина
plugin-net-timed-out = Сеть не ответила вовремя. Проверьте подключение и повторите
plugin-net-failed = Не удалось связаться с { $origin }. Проверьте подключение и повторите
plugin-listen-port-not-asked = Плагин просит принимать обращения на порт { $port }, которого нет в его манифесте
plugin-listen-not-carried = Эта версия программы не открывает плагинам порт { $port }

## qymcad-gpu: почему видеокарта не рисует

gpu-no-adapter = Не найден графический адаптер, на котором можно рисовать это окно. Чаще всего не установлен драйвер видеокарты или установленный не работает. Установите или обновите драйвер видеокарты
gpu-device-not-opened = Не удалось открыть видеокарту: { $driver }. Обновление драйвера видеокарты может это исправить
gpu-samples-unsupported = Видеокарта не рисует со сглаживанием уровня { $samples }. Выберите другой уровень сглаживания в настройках
gpu-device-lost = Драйвер отобрал видеокарту: { $driver }. Перезапустите программу; если это повторится, обновите драйвер видеокарты
gpu-device-destroyed = Видеокарта перестала рисовать: { $driver }. Перезапустите программу
gpu-out-of-memory = У видеокарты кончилась память: { $driver }. Закройте другие программы, которые её занимают, или скройте часть модели
gpu-call-refused = Видеокарта отказала в вызове рисования: { $driver }. Сообщите об этом через Справка -> Сообщить о проблеме
gpu-driver-failed = Сбой драйвера видеокарты: { $driver }. Обновление драйвера может это исправить

## qymcad-raster: почему снимок не сделан

picture-empty = Снимок { $width } x { $height } пикс. пуст: обе стороны должны быть больше нуля
picture-too-large = Снимок { $width } x { $height } пикс. слишком велик: допустимо не больше { $most } пикс.
picture-pixels-mismatch = Снимку { $width } x { $height } пикс. передано пикселей: { $given }
picture-unreadable = Файл не является картинкой PNG, которую читает программа (байт: { $bytes })
picture-not-written = Снимок { $width } x { $height } пикс. не удалось записать в PNG
picture-nothing-shown = Ничего не показано, снимать нечего. Сначала покажите тело
picture-unfinished = Рисование прервалось на полпути, снимок не закончен. Повторите
picture-not-drawn = Кадр { $width } x { $height } пикс., с которого снимать, ещё не нарисован
picture-card-lost = Видеокарта перестала рисовать: вид теперь рисует процессор. Чтобы снова рисовала карта, перезапустите программу
window-card-lost = Видеокарта перестала отвечать, а на другой окно не открывается. Программа закончила работу. Несохранённая работа будет предложена при следующем запуске
picture-card-faulted = Видеокарта сбилась, рисуя снимок. Повторите; если это повторится, обновите драйвер видеокарты
free-words = { $text }

## qymcad-viewport: тройка осей рядом с кубом навигации

viewport-axis-x = X
viewport-axis-y = Y
viewport-axis-z = Z

## qymcad-shell: панели, карточки и диалоги

shell-unknown-panel = Панели { $panel } нет
shell-not-in-layout = Панель { $panel } стоит в меню или в середине окна: её нельзя переместить, скрыть или изменить в размере
shell-panel-pinned = Панель { $panel } остаётся у своего края окна
shell-panel-never-hidden = Панель { $panel } нельзя скрыть
shell-over-only-top-bottom = Поверх вида может стоять только панель сверху или снизу, а панель { $panel } стоит сбоку
shell-unknown-dialog = Диалога { $dialog } нет
shell-contribution-taken = Уже зарегистрировано: { $contribution }
shell-panel-taken = Панель { $panel } уже зарегистрирована
shell-card-taken = Карточка { $card } уже зарегистрирована
shell-dialog-taken = Диалог { $dialog } уже зарегистрирован

## qymcad-settings и qymcad-ui: настройки

settings-language-follow = Как в системе

## qymcad-ui: поля, списки и справка

field-comes-to = = { $value }{ $unit }
field-path-join = { $outer } -> { $inner }
frame-field-refused = { $field }: { $why }
field-step-down = Уменьшить на шаг
field-step-up = Увеличить на шаг
words-list-more = и ещё { $n }
help-list-number = { $number }.
help-picture-missing = Картинку { $path } показать не удаётся

## qymcad-words: соединение списка

list-join = { $head }, { $tail }

## qymcad-diag - the run journal, the crash report and the problem report

# A run journal file could not be written, set aside or cleared
diag-journal-not-written = Не удалось записать журнал работы. Проверьте, что на диске есть свободное место.
# A crash report file could not be written
diag-report-not-written = Не удалось записать отчёт о сбое. Проверьте, что на диске есть свободное место.
# Report a problem: the folder for the gathered files could not be created
report-folder-not-made = Не удалось создать папку для отчёта.
# Report a problem: the ticked picture of the window was not gathered
report-missing-screenshot = Снимок окна не приложен.
# Report a problem: the ticked build and machine details were not gathered
report-missing-environment = Сведения о сборке и машине не приложены.
# Report a problem: the ticked last crash file was not gathered
report-missing-crash = Последний файл сбоя не приложен: его нет или его не удалось прочитать.
# Report a problem: the ticked document was not gathered
report-missing-document = Документ не приложен: он не сохранён или его файл не удалось прочитать.
# Report a problem: a file to attach could not be read
report-not-read = Не удалось прочитать файл для вложения.

## qymcad-fonts - a font file that was not taken

# A font file chosen by the person cannot be read
font-unreadable = Не удалось прочитать файл шрифта { $path }. Проверьте, что файл существует и программе разрешено его читать.
# A font file past the size limit, sizes in whole megabytes
font-too-big = Файл { $path } занимает { $megabytes } МБ, а файл шрифта может занимать не больше { $limit } МБ. Выберите файл шрифта.
# A file chosen as a font holds no font face
font-not-a-font = Файл { $path } не является шрифтом. Выберите файл TTF, OTF или TTC.

## qymcad-home - the person's files and resources

# Saving over or removing a resource that is built into the program
home-built-in-kept = { $id } встроен в программу: его нельзя изменить или удалить.
home-import-id-held = У вас уже есть { $id }: переименуйте или удалите его и импортируйте снова.
# Saving a resource whose content carries another id than the one asked
home-bytes-not-the-item = Содержимое не относится к { $id }: в нём записан другой идентификатор. Ничего не сохранено.
# The reason inside a read, write or remove failure: the data is damaged
home-cause-damaged = файл повреждён
# The reason inside a read, write or remove failure: no permission
home-cause-denied = нет доступа
# The reason inside a read, write or remove failure: the name is taken
home-cause-exists = такой файл уже есть
# The reason inside a read, write or remove failure: no space left
home-cause-full = диск заполнен
# The reason inside a read, write or remove failure: nothing at the path
home-cause-not-found = файл или папка не найдены
# The reason inside a read, write or remove failure: any other system error
home-cause-other = система отказала
# The reason inside a read, write or remove failure: a read-only disk
home-cause-read-only = диск доступен только для чтения
# Saving a resource whose id cannot become a file name
home-id-not-a-name = { $id } нельзя использовать как имя файла. Выберите имя из букв и цифр.
# Writing a folder whose file name points outside it
home-name-leaves-folder = Имя { $name } ведёт за пределы своей папки. Используйте имя без .. и без косой черты в начале.
# The system gives the program no per-user folder
home-no-folder = Система не выделила программе папку для файлов пользователя: настройки и ресурсы не сохранятся.
# Every numbered name for a new file is taken
home-no-free-name = Свободного имени файла не осталось. Удалите или переименуйте старые копии и повторите.
# Writing to a path that has no folder above it
home-no-parent = У пути { $path } нет папки, куда можно записать. Выберите путь внутри папки.
# Removing a resource that is not among the person's own
home-no-such-resource = { $id } не найден.
# A program of the system (file manager, browser) could not be started
home-os-start-failed = Не удалось запустить программу { $program }. Проверьте, что она установлена.
# Removing a resource whose file lies outside its folder
home-outside-folder = { $path } лежит вне папки ресурсов и не удаляется.
# A file or folder could not be read; the cause is one of the home-cause-* words
home-read-failed = Не удалось прочитать { $path }: { $cause }.
# A file or folder could not be removed; the cause is one of the home-cause-* words
home-remove-failed = Не удалось удалить { $path }: { $cause }.
# A resource past its size limit, the limit in whole kilobytes
home-too-big = { $path } больше { $kilobytes } КБ и не читается.
# A file of a resource folder with an extension given to the kind by mistake (a theme zipped as .zip)
home-wrong-extension = { $path } не читается: файлы этой папки должны оканчиваться на { $wanted }.
# A resource folder holding more files than its kind allows
home-too-many-files = { $limit ->
    [one] В { $path } больше { $limit } файла, он не читается.
    [few] В { $path } больше { $limit } файлов, он не читается.
    [many] В { $path } больше { $limit } файлов, он не читается.
   *[other] В { $path } больше { $limit } файла, он не читается.
}
# A file or folder could not be written; the cause is one of the home-cause-* words
home-write-failed = Не удалось записать { $path }: { $cause }.
# Saving a folder where the kind keeps a file, or a file where it keeps a folder
home-wrong-shape = У { $id } не тот вид: вместо файла дана папка или вместо папки файл.

## qymcad-icons - the manifest of an icon theme

# An icon theme manifest that is not RON text
icon-manifest-not-ron = Не удалось прочитать манифест набора: ошибка в строке { $line }, столбце { $column }: { $wrong }.
# A required field of the manifest is empty; the field is its caption
icon-manifest-empty = Поле { $field } пустое. Заполните его.
# A field of the manifest past its length; the translation tag is empty for the manifest's own text
icon-manifest-too-long = { $limit ->
    [one] Поле { $field } (перевод { $locale }) длиннее { $limit } символа. Сократите его.
    [few] Поле { $field } (перевод { $locale }) длиннее { $limit } символов. Сократите его.
    [many] Поле { $field } (перевод { $locale }) длиннее { $limit } символов. Сократите его.
   *[other] Поле { $field } (перевод { $locale }) длиннее { $limit } символа. Сократите его.
}
# The theme id breaks its character rule
icon-manifest-id-characters = Идентификатор набора может содержать только строчные латинские буквы, цифры, дефисы и подчёркивания и должен начинаться и заканчиваться буквой или цифрой.
# A one-line field of the manifest carries a line break or a control character
icon-manifest-control-characters = Поле { $field } (перевод { $locale }) содержит перенос строки или управляющий символ. Удалите его.
# A field of the manifest stacks combining marks over one letter
icon-manifest-stacked-marks = В поле { $field } (перевод { $locale }) над одной буквой стоит несколько диакритических знаков. Удалите лишние.
# The manifest carries more translations than allowed
icon-manifest-too-many-translations = { $limit ->
    [one] В манифесте больше { $limit } перевода. Удалите лишние.
    [few] В манифесте больше { $limit } переводов. Удалите лишние.
    [many] В манифесте больше { $limit } переводов. Удалите лишние.
   *[other] В манифесте больше { $limit } перевода. Удалите лишние.
}
# A translation of the manifest is keyed by something that is not a language tag
icon-manifest-bad-locale = { $tag } не является кодом языка. Укажите код вида en или pt-BR.
# The manifest could not be turned into text
icon-manifest-not-written = Не удалось записать манифест набора.

## qymcad-icons - an SVG file of an icon theme that is refused

# The viewBox is not four numbers
icon-svg-bad-viewbox = Строка { $line }, столбец { $column }: viewBox не состоит из четырёх чисел.
# A DOCTYPE or an entity declaration
icon-svg-doctype = Строка { $line }, столбец { $column }: DOCTYPE и объявления сущностей не допускаются.
# An attribute of an editor's metadata
icon-svg-editor-attribute = Строка { $line }, столбец { $column }: атрибут редактора { $name } не допускается. Сохраните файл как простой SVG.
# A namespace of an editor's metadata
icon-svg-editor-namespace = Строка { $line }, столбец { $column }: пространство имён редактора { $name } не допускается. Сохраните файл как простой SVG.
# A viewBox without a positive width and height
icon-svg-empty-viewbox = Строка { $line }, столбец { $column }: у viewBox нет положительной ширины и высоты.
# An event handler attribute such as onclick
icon-svg-event-handler = Строка { $line }, столбец { $column }: обработчик событий { $name } не допускается.
# A CSS @import or url() that reaches outside the file
icon-svg-external-css = Строка { $line }, столбец { $column }: стиль загружает что-то извне файла (@import или url()); это не допускается.
# A reference outside the file
icon-svg-external-reference = Строка { $line }, столбец { $column }: ссылка ведёт за пределы файла; допускается только ссылка внутри него, например #shape.
# An element the policy forbids (script, foreign object, editor metadata)
icon-svg-forbidden-element = Строка { $line }, столбец { $column }: элемент { $name } не допускается.
# No svg root element
icon-svg-missing-root = Строка { $line }, столбец { $column }: нет корневого элемента svg.
# No viewBox on the root
icon-svg-missing-viewbox = Строка { $line }, столбец { $column }: у корневого элемента нет viewBox.
# More than one root element
icon-svg-multiple-roots = Строка { $line }, столбец { $column }: в файле больше одного корневого элемента.
# The cleaner cannot make the file pass
icon-svg-needs-manual-repair = Строка { $line }, столбец { $column }: файл нельзя очистить автоматически. Исправьте его в редакторе SVG.
# An icon whose viewBox is not square
icon-svg-not-square = Строка { $line }, столбец { $column }: viewBox значка должен быть квадратным.
# A file that is not UTF-8 text
icon-svg-not-utf8 = Строка { $line }, столбец { $column }: файл не является текстом UTF-8.
# Text that is not well-formed XML
icon-svg-not-xml = Строка { $line }, столбец { $column }: текст не является правильным XML.
# A NUL byte in the file
icon-svg-nul-byte = Строка { $line }, столбец { $column }: в файле есть байт NUL, которого не бывает в тексте SVG.
# Text, CDATA or a reference outside the root element
icon-svg-outside-root = Строка { $line }, столбец { $column }: содержимое стоит вне корневого элемента.
# A processing instruction
icon-svg-processing-instruction = Строка { $line }, столбец { $column }: инструкции обработки не допускаются.
# An embedded raster image
icon-svg-raster-image = Строка { $line }, столбец { $column }: встроенное растровое изображение не допускается; нарисуйте значок векторными фигурами.
# The root element is another element
icon-svg-root-not-svg = Строка { $line }, столбец { $column }: корневой элемент { $name }, а не svg.
# A javascript: address
icon-svg-script = Строка { $line }, столбец { $column }: адрес javascript: не допускается.
icon-file-too-big = Файл больше, чем может быть иконка.
icon-file-not-text = Файл не текстовый.
# A colour variable not written --name
icon-svg-token-not-dashed = Строка { $line }, столбец { $column }: цветовая переменная должна быть записана как --name.
# A var( without its closing parenthesis
icon-svg-token-unclosed = Строка { $line }, столбец { $column }: у var( нет закрывающей скобки.
# A colour token without a fallback colour
icon-svg-token-without-fallback = Строка { $line }, столбец { $column }: у цветового токена нет запасного цвета. Запишите var(--name, #rrggbb).
# var() nested deeper than ten levels
icon-svg-tokens-too-deep = Строка { $line }, столбец { $column }: var() вложены глубже десяти уровней.
# An SVG file past the size of its use, the limit in bytes
icon-svg-too-big = { $limit ->
    [one] Строка { $line }, столбец { $column }: файл больше { $limit } байта.
    [few] Строка { $line }, столбец { $column }: файл больше { $limit } байт.
    [many] Строка { $line }, столбец { $column }: файл больше { $limit } байт.
   *[other] Строка { $line }, столбец { $column }: файл больше { $limit } байта.
}
# The root element is not closed
icon-svg-unclosed-root = Строка { $line }, столбец { $column }: корневой элемент не закрыт.
# An entity that is neither one of the five XML ones nor a character reference
icon-svg-undeclared-entity = Строка { $line }, столбец { $column }: необъявленная сущность; допускаются только пять сущностей XML и ссылки на символы.
# A closing tag with nothing open
icon-svg-unexpected-close = Строка { $line }, столбец { $column }: закрывающий тег ничего не закрывает.
# A colour token the program does not have
icon-svg-unknown-token = Строка { $line }, столбец { $column }: в программе нет цветового токена { $name }.
# An xml:base attribute
icon-svg-xml-base = Строка { $line }, столбец { $column }: атрибут xml:base не допускается.

## qymcad-icons - an icon theme package or folder that is refused

# A file of a theme package that inflates far past its packed size
icon-theme-bomb = Файл { $path } в пакете распаковывается во много раз больше, чем занимает в сжатом виде. Пакет не открыт.
# A file of a theme package larger than any file a theme carries
icon-theme-file-too-big = Файл { $path } в пакете слишком велик для набора иконок.
# A folder of an icon theme could not be read
icon-theme-folder-not-read = Не удалось прочитать папку набора иконок.
# The manifest.ron of a theme is not UTF-8 text
icon-theme-manifest-not-text = Файл manifest.ron набора не является текстом UTF-8.
# The manifest.ron of a theme is larger than any manifest
icon-theme-manifest-too-big = Файл manifest.ron набора слишком велик.
# A theme without its manifest.ron
icon-theme-no-manifest = В наборе нет файла manifest.ron.
# A theme package could not be written
icon-theme-not-written = Не удалось записать пакет набора иконок.
# A file taken for a theme package whose archive cannot be read
icon-theme-not-zip = Файл не является пакетом набора иконок: его архив не читается.
# A theme package larger than any package
icon-theme-too-big = Пакет набора иконок слишком велик.
# A theme package with more files than any theme
icon-theme-too-many-files = В пакете больше файлов, чем может быть в наборе иконок.
# All files of a theme package together unpack past the limit
icon-theme-unpacked-too-big = Файлы пакета вместе распаковываются в больший объём, чем допустимо для набора иконок.
# A path in a theme package that climbs out of the theme or is absolute
icon-theme-unsafe-path = В пакете есть путь { $path }, ведущий за пределы набора. Пакет не открыт.

## qymcad-jobs - background work and its end

# The name of a background job: saving a copy for recovery
job-kind-autosave = Автосохранение
# The name of a background job: writing a file of another format
job-kind-export = Экспорт
# The name of a background job: reading a file of another format
job-kind-import = Импорт
# The name of a background job: checking placed bodies for interference
job-kind-interference = Проверка пересечений
# The name of a background job: opening a project file
job-kind-load = Открытие
# The name of a background job: one long calculation
job-kind-question = Расчёт
# The name of a background job: loading the exact shapes of imported bodies after an open
job-kind-raise-imports = Загрузка импортированных тел
# The name of a background job: rebuilding the bodies and placements
job-kind-rebuild = Перестроение
# The name of a background job: recognising the faces of a mesh for a preview
job-kind-recognise = Распознавание граней
# The name of a background job: saving the project
job-kind-save = Сохранение
# The name of a background job: building the preview of the command in hand
job-kind-trial = Предпросмотр
# The name of a background job: looking for and removing the autosaves the program keeps
job-kind-upkeep = Уборка своих файлов
# A job that never ran: the program was closing
job-not-run = { $job }: не запущено, программа завершает работу.
# A stop asked for a job that is no longer running
job-not-running = Эта задача уже не выполняется.
# A stop asked for a job that is all or nothing
job-not-stoppable = { $job }: нельзя остановить на полпути. Дождитесь завершения.
# A job ended with an internal error
job-panicked = { $job }: завершилось внутренней ошибкой. Сохраните документ под новым именем и сообщите о проблеме.
# A job stopped at the person's request
job-stopped = { $job }: остановлено.

## qymcad-library - parts library and templates

# A category file of the parts library that does not read
library-category-broken = Не удалось прочитать файл категории библиотеки.
# A library category given without its folder
library-category-unnamed = Категории библиотеки нужна своя папка.
# A file put into the parts library that is not a QymCAD document
library-not-a-bundle = Файл не является документом QymCAD и не может войти в библиотеку.
# A library part without a name or a category
library-part-unnamed = У изделия библиотеки нет имени или категории. Введите имя и выберите категорию.
# A file taken for a template that is not a QymCAD document
template-not-a-document = Файл не является документом QymCAD и не может быть шаблоном.
# A template without a name
template-unnamed = У шаблона нет имени. Введите имя шаблона.

## qymcad-scheme - a colour scheme file or change that is refused

# Changing a built-in colour scheme
scheme-built-in-is-fixed = Встроенную цветовую схему нельзя изменить. Сделайте копию и измените её.
# A colour scheme given a blank name
scheme-name-empty = Имя схемы пустое. Введите имя.
# Every numbered copy name of a colour scheme is taken
scheme-no-free-id = Для новой копии схемы не осталось свободного имени. Удалите старые копии и повторите.
# A colour scheme file with neither an id nor a name
scheme-no-id-nor-name = В файле схемы нет ни идентификатора, ни имени.
# A folder given where a colour scheme is one file
scheme-not-a-file = Цветовая схема хранится одним файлом, а не папкой.
# A colour scheme file that is not RON text
scheme-not-ron = Не удалось прочитать файл схемы: ошибка в строке { $line }, столбце { $column }: { $wrong }.
# A colour scheme file that is not text
scheme-not-text = Файл схемы не является текстом.
# A colour scheme could not be turned into text
scheme-not-written = Не удалось записать цветовую схему.
# A shading number of a scheme outside 0..1; the number is named by its caption
scheme-shading-out-of-range = Значение «{ $what }» должно быть от 0 до 1.
# A colour scheme file past the size limit, the limit in bytes
scheme-too-big = { $limit ->
    [one] Файл схемы больше { $limit } байта.
    [few] Файл схемы больше { $limit } байт.
    [many] Файл схемы больше { $limit } байт.
   *[other] Файл схемы больше { $limit } байта.
}
# A colour name in a scheme file the program does not know
scheme-unknown-colour = В программе нет цвета { $name }. Проверьте написание.

## qymcad-settings - choices, the settings file and refused changes

# Binding a key to an action no row declares
hotkeys-no-such-action = Нет действия { $action }, которому можно назначить клавишу.
# Settings, autosave interval: the value zero
settings-autosave-off = Выключено
# Settings, where the buttons of the bar stand
settings-bar-align-centre = Посередине
# Settings, where the buttons of the bar stand
settings-bar-align-end = В конце
# Settings, where the buttons of the bar stand
settings-bar-align-start = В начале
# Settings, lines of buttons in the bar
settings-bar-lines-one = Один
# Settings, lines of buttons in the bar
settings-bar-lines-two = Два
# A settings file that does not read and could not be moved aside; factory settings are used
settings-file-broken = Файл настроек { $path } повреждён, и его не удалось перенести в { $aside }. Используются заводские настройки.
# A settings file that does not read, moved aside; factory settings are used
settings-file-put-aside = Файл настроек { $path } был повреждён и перенесён в { $aside }. Используются заводские настройки.
# Settings, antialiasing samples
settings-msaa-eight = 8x
# Settings, antialiasing samples
settings-msaa-four = 4x
# Settings, antialiasing samples
settings-msaa-two = 2x
# A change of a setting the program does not have
settings-no-such-row = Такой настройки нет.
settings-row-not-a-code = Настройка { $name } названа так, что её не прочтёт ни один инструмент.
# The settings could not be turned into text for their file
settings-not-written = Не удалось записать настройки в { $path }.
# Load from a file: the file is not a settings profile
settings-profile-broken = Файл { $path } не является профилем настроек. Выберите файл, записанный командой «Сохранить в файл».
# Load from a file: the file is larger than any settings profile
settings-profile-too-big = Файл { $path } слишком велик для профиля настроек.
# A change of a choice setting to a choice it does not have
settings-unknown-choice = У этой настройки нет варианта { $code }.
# A number outside the range of its setting; the reason says the range
settings-value-refused = Значение «{ $setting }» не принято: { $why }
# A stored number outside its range, put back to the factory value at load
settings-value-reset = Сохранённое значение «{ $setting }» вышло за допустимые пределы и сброшено к заводскому.
# A change of a setting with a value of another kind
settings-wrong-kind = Эта настройка не принимает значение такого вида.

## qymcad-threads - the threads of a calculation

# One item of a parallel calculation ended with an internal error; items counted from 1
threads-item-panicked = Элемент { $index } расчёта завершился внутренней ошибкой.
# One item of a parallel calculation got no answer; items counted from 1
threads-item-unanswered = Элемент { $index } расчёта остался без ответа.
# No thread of a calculation could be started
threads-no-thread-started = Программе не удалось запустить потоки для расчёта (запрошено: { $count }). Закройте другие программы, чтобы освободить память, и повторите.

## qymcad-update - why the update check got no answer

# The update site answered with an error status
update-failure-http = Сайт обновлений ответил ошибкой { $status }. Повторите позже.
# The thread of the update check could not be started
update-failure-no-thread = Не удалось запустить проверку обновлений. Закройте другие программы, чтобы освободить память, и повторите.
# An install that cannot ask for updates itself (a sandbox without network)
update-failure-not-in-this-install = Эта установка не может сама проверить обновления. Обновляйте программу тем же способом, каким она установлена.
# The update site answered with something other than the release record
update-failure-not-our-record = Сайт обновлений дал неожиданный ответ. Повторите позже.
# The update site did not answer within the time allowed
update-failure-timeout = Сайт обновлений не ответил вовремя. Проверьте подключение к сети и повторите.
# The answer of the update site was longer than any release record
update-failure-too-big = Сайт обновлений прислал слишком много данных. Повторите позже.
# No network, an address that does not resolve, or a refused connection
update-failure-unreachable = Не удалось связаться с сайтом обновлений. Проверьте подключение к сети.

## qymcad-view - the names of standard views

# View cube and status line: a view from a corner of the cube
view-corner = Вид с угла
# View cube and status line: a view from an edge of the cube
view-edge = Вид с ребра
# View cube and status line: the home view
view-home = Начальный вид
