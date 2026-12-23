### Слова моделі: назви записів і операцій, назви кроків скасування, відмови документа,
### перебудова, файли, сесія та сцена.
### Ключі ліворуч — ідентифікатори, їх не перекладають. Праворуч — те, що бачить користувач.

## qymcad-doc — назви записів і видів операцій

# Слова для виду запису, що не має власної назви.
record-external-ref = Посилання на іншу деталь
record-sketch-point = Точка ескізу
record-sketch-curve = Крива ескізу
record-constraint = Зв'язок
record-figure = Фігура
record-sketch-pattern = Масив ескізу
record-sketch-mirror = Дзеркало ескізу
record-text = Текст
record-note = Нотатка
record-projection = Проєкція
record-offset = Еквідистанта
record-contour = Контур

# Назва, яку дала програма: вид запису і його номер («Обертальне 2»).
name-auto-kind = { $kind } { $ordinal }
name-auto-sketch = Ескіз { $ordinal }
name-auto-part = Деталь { $ordinal }
name-auto-assembly = Збірка { $ordinal }
name-auto-body = Тіло { $ordinal }
name-auto-node = Операція { $ordinal }
name-auto-plane = Площина { $ordinal }
name-auto-point = Точка { $ordinal }
name-auto-axis = Вісь { $ordinal }
name-auto-joint = З'єднання { $ordinal }
name-auto-connector = Опора { $ordinal }
name-auto-mate = Зв'язок { $ordinal }
name-auto-relation = Відношення { $ordinal }
name-auto-comp-pattern = Масив компонентів { $ordinal }
name-auto-param = Параметр { $ordinal }

# Назва виду операції на стрічці.
feature-sketch = Ескіз
feature-plane = Площина
feature-point = Точка
feature-axis = Вісь
feature-prism = Видавлювання
feature-revolve = Обертання
feature-sweep = Протягування
feature-loft = Лофт
feature-primitive = Примітив
feature-fillet = Скруглення
feature-chamfer = Фаска
feature-shell = Оболонка
feature-draft = Ухил
feature-hole = Отвір
feature-thread = Різьба
feature-auger = Шнек
feature-push-face = Тягнути грань
feature-remove-face = Видалити грань
feature-thicken = Потовщення
feature-face-copy = Копія грані
feature-offset-surface = Зміщення поверхні
feature-surface-replace = Замінити грань
feature-patch = Заплатка
feature-stitch = Зшивка
feature-trim = Обрізка поверхні
feature-split-face = Розділити грані
feature-split-body = Розділити тіло
feature-mirror = Дзеркало
feature-linear-array = Лінійний масив
feature-circular-array = Круговий масив
feature-body-boolean = Поєднання тіл
feature-move = Перенесення
feature-piece = Шматок деталі
feature-mirror-part = Дзеркальна деталь
feature-instance = Копія деталі
feature-comp-pattern = Масив компонентів
feature-import = Імпорт
feature-mesh-piece = Сітка з файлу
feature-mesh-solid = Тіло з сітки
feature-mesh-recognised = Розпізнана сітка

# Відмови документа.
value-not-clearable = Це значення не можна залишити порожнім: воно потрібне елементу. Введіть значення.
world-no-place = Цей елемент не має місця в просторі, тож його не можна показати чи виміряти у в'юпорті.

## qymcad-ops — назви кроків скасування, по одній на запит

# Ескіз
op-sketch-replace-seat = Перенести ескіз «{ $name }» на іншу площину
op-sketch-plane-where-it-stands = Побудувати площину там, де стоїть ескіз
op-sketch-set-origin = Перемістити ескіз «{ $name }» у його площині
op-sketch-note = Розмістити нотатку
op-sketch-make-driving = Зробити розмір керувальним
op-sketch-make-driven = Зробити розмір довідковим
op-sketch-cut-at-crossing = Розрізати дві криві в місці перетину
op-sketch-power-trim = Обрізати вздовж шляху
op-sketch-corner-size = Змінити розмір кута
op-sketch-scale = Масштабувати криві
op-sketch-pattern-delete = Видалити масив кривих
op-sketch-projection-release = Відв'язати проєкцію
op-sketch-projection-remove = Прибрати проєкцію
op-sketch-projections-lay = Покласти спроєктовані ребра
op-sketch-figure-size = Змінити розмір фігури
op-sketch-accept-found = Прийняти площину, знайдену для ескізу «{ $name }»
op-sketch-reference-point = Розмістити опорну точку
op-sketch-switch-dimension = Перемкнути розмір
op-sketch-move-note = Перемістити нотатку
op-sketch-node-tangent = Змінити дотичну у вузлі сплайна
op-sketch-stitch = Зшити близькі точки
op-sketch-move-to-component = Перенести ескіз «{ $name }» до іншого компонента

# Збірка
op-new-part = Нова деталь
op-new-assembly = Нова збірка
op-clone-component = Дублювати «{ $name }»
op-show-component = Показати «{ $name }»
op-hide-component = Сховати «{ $name }»
op-show-in-context = Показати «{ $name }» у контексті
op-hide-in-context = Сховати «{ $name }» у контексті
op-refused-not-around = Навколо деталі в контексті можна показати чи сховати лише деталь тієї ж збірки
op-add-to-context = Додати «{ $name }» до контексту
op-remove-from-context = Прибрати «{ $name }» з контексту
op-refused-not-in-context = Цей компонент не додавався до контексту
op-refused-in-context-already = Цей компонент уже в контексті або містить деталь
op-show-all-components = Показати всі компоненти
op-hide-all-components = Сховати всі компоненти
op-change-joint = Змінити з'єднання «{ $name }»
op-change-connector = Змінити опору «{ $name }»
op-delete-connector = Видалити опору «{ $name }»
op-change-mate = Змінити зв'язок «{ $name }»
op-change-relation = Змінити відношення «{ $name }»
op-change-comp-pattern = Змінити масив «{ $name }»
op-delete-comp-pattern = Видалити масив «{ $name }»
op-add-external-ref = Послатися з «{ $name }» на іншу деталь
op-remove-external-ref = Прибрати посилання «{ $name }»

# Операції стрічки
op-change-node = Змінити «{ $name }»
op-move-body = Перенести тіло
op-delete-body = Видалити тіло «{ $name }»
op-accept-found-by-place = Прийняти посилання, знайдені для «{ $name }»
op-set-body-look = Змінити вигляд тіла
op-reorder-node = Змінити порядок «{ $name }»
op-set-fill = Змінити області «{ $name }»

# Значення й параметри
op-add-param = Новий параметр «{ $name }»
op-rename-name = Перейменувати «{ $from }» на «{ $to }»
op-set-named-value = Змінити «{ $name }»
op-set-value = Змінити значення
op-name-value = Назвати значення «{ $name }»
op-unname-value = Прибрати назву «{ $name }»
op-clear-named-value = Очистити «{ $name }»
op-clear-value = Очистити значення

# Документ
op-set-meta = Змінити властивості проєкту
op-set-units = Одиниці: { $units }
op-date-created = Датувати документ
op-free-contour-offset = Змістити контур
op-free-contour-mirror = Віддзеркалити контур
op-free-contour-row = Розставити контур у ряд
op-free-contour-combine = Об'єднати два контури
op-free-contour-move = Перемістити контур
op-free-contour-turn = Повернути контур
op-free-contour-scale = Масштабувати контур
op-free-contour-delete = Видалити контури
units-millimetre = Міліметри
units-inch = Дюйми

# Файли, буфер обміну й пакети кроків
op-land-import = Імпортувати «{ $file }»
op-land-drawing = Імпортувати кресленик «{ $file }»
op-rescale-import = Змінити масштаб «{ $file }»
op-remove-source = Прибрати файл «{ $file }»
op-graft-part = Вставити виріб із бібліотеки
op-paste-components = { $count ->
    [one] Вставити { $count } компонент
    [few] Вставити { $count } компоненти
   *[other] Вставити { $count } компонентів
}
op-move-components = { $count ->
    [one] Перенести сюди { $count } компонент
    [few] Перенести сюди { $count } компоненти
   *[other] Перенести сюди { $count } компонентів
}
op-paste-sketch = Вставити ескіз
op-paste-feature = Вставити операцію
op-paste-geometry = { $count ->
    [one] Вставити { $count } криву
    [few] Вставити { $count } криві
   *[other] Вставити { $count } кривих
}
op-move-geometry = { $count ->
    [one] Перенести сюди { $count } криву
    [few] Перенести сюди { $count } криві
   *[other] Перенести сюди { $count } кривих
}
op-batch = Кілька кроків
op-batch-steps = { $steps }

## qymcad-ops — підписи чисел операції

f-step-x = Крок X
f-step-y = Крок Y
f-step-z = Крок Z
f-step-along = Крок уздовж ребра
f-step2-x = Крок 2 X
f-step2-y = Крок 2 Y
f-step2-z = Крок 2 Z
f-step2-along = Крок 2 уздовж ребра
f-step3-x = Крок 3 X
f-step3-y = Крок 3 Y
f-step3-z = Крок 3 Z
f-step3-along = Крок 3 уздовж ребра
f-scale = Масштаб
f-move-x = Перенесення X
f-move-y = Перенесення Y
f-move-z = Перенесення Z
f-turn-x = Поворот навколо X
f-turn-y = Поворот навколо Y
f-turn-z = Поворот навколо Z
th-starts = Заходи
part-at-x = Положення X
part-at-y = Положення Y
part-at-z = Положення Z
part-dir-x = Напрямок X
part-dir-y = Напрямок Y
part-dir-z = Напрямок Z

## qymcad-ops — відмови ескізу

sketch-shape-no-size = Фігура не має розміру: її точки збіглися або лежать на одній прямій. Розведіть точки й спробуйте ще раз.
sketch-pattern-too-large = Масив із { $count } екземплярів більший, ніж будує програма. Зменшіть кількість.
sketch-pattern-no-direction = Вибране не дає напрямку ряду масиву. Виберіть пряму ескізу, яку не поклав масив.
sketch-pattern-no-path = Вибрані криві не складають одного шляху. Виберіть криві, з'єднані кінець до кінця, жодна з яких не покладена масивом.
sketch-mirror-no-axis = Вибраний елемент не дає прямої, відносно якої віддзеркалювати. Виберіть пряму лінію або вісь.
sketch-corner-not-two-curves = Тут немає кута: дві криві мають закінчуватися в одній точці. Виберіть дві криві, що сходяться кінцями.
sketch-corner-straight-joint = Криві з'єднуються вздовж однієї прямої: кута для скруглення чи фаски немає.
sketch-corner-straight-passed = Прямих стиків пропущено: { $count } — кута там немає.
sketch-corner-does-not-fit = Скруглення чи фаска не вміщується в кут, тож жоден кут не змінено. Зменште значення.
sketch-not-a-corner = Ця крива не є скругленням чи фаскою кута, тож розміру кута в неї немає.
sketch-figure-size-kind = Цей розмір належить фігурі іншого виду.
sketch-no-crossing = Криві не перетинаються.
sketch-extend-meets-nothing = Подовжена крива ні з чим не перетнеться. Накресліть криву, до якої вона дійде, або виберіть інший кінець.
sketch-extend-end-joined = Цей кінець з'єднано з іншою кривою: подовження розірвало б з'єднання. Виберіть вільний кінець.
sketch-break-at-end = Розрив у кінці кривої нічого не розрізає. Виберіть точку всередині кривої.
sketch-frame-point = Початок координат і осі ескізу не можна перемістити чи видалити.
sketch-nothing-chosen = Нічого не вибрано. Виберіть криві або точки, з якими працювати.
sketch-constraint-redundant = Ескіз уже це має: зв'язок нічого не додасть.
sk-place-held = Зв'язки ескізу тримають це в іншому місці. Зніміть зв'язок, що тримає, або наберіть інше місце.
sketch-constraint-conflicts = Зв'язок суперечить зв'язкам і розмірам, що вже є в ескізі. Видаліть один із них, змініть значення або зробіть розмір довідковим.
sketch-constraint-measures = Це розмір, а не зв'язок. Додайте його інструментом «Розмір».
sketch-dimension-measures-nothing = Цей зв'язок нічого не вимірює, тож розміром він бути не може.
sketch-not-a-dimension = Цей зв'язок не є розміром.
sketch-reference-no-place = Крива не має такого місця. Вкажіть середину відрізка чи дуги або чверть, до якої доходить крива.
sketch-reference-held = Там уже стоїть точка. Скористайтеся цією точкою.
sketch-dimension-no-switch = Цей розмір так перемкнути не можна.
sketch-not-a-spline-node = Ця точка не є вузлом сплайна.
sketch-move-same-component = Ескіз уже в цьому компоненті.
sketch-move-on-face = Ескіз на грані тіла лишається в компоненті цього тіла.
free-contour-gone = Контуру вже немає в документі.
free-contour-broken = Криві контуру не з'єднуються. Видаліть контур і накресліть його знову.
free-contour-not-closed = Контур розімкнений. Виберіть замкнений контур.
free-contour-combine-itself = Виберіть два різні контури.
sketch-constraint-same-point = Зв'язок не може прив'язати точку до неї самої. Виберіть дві різні точки.
sketch-text-empty = Текст порожній. Введіть хоча б одну літеру.
sketch-note-empty = Нотатка порожня. Введіть хоча б одну літеру.
sketch-too-few-points = Потрібно щонайменше дві точки.
sketch-seat-face-of-own-part = Ця грань належить деталі самого ескізу, а не іншій деталі.
sketch-seat-face-of-other-part = Ця грань належить іншій деталі. Виберіть її як грань іншої деталі, щоб ескіз зберіг посилання на неї.
sketch-seat-plane-of-other-part = Ця опорна площина належить іншій деталі. Виберіть площину деталі самого ескізу або грань іншої деталі.
sketch-seat-built-on-it = Ескіз не може читати те, що побудовано з нього самого. Виберіть іншу грань, площину або тіло.
sketch-projections-nothing-to-lay = Класти нічого: кожне спроєктоване ребро вже має свою криву, або для них ще нічого не побудовано.
sketch-scale-factor = Коефіцієнт масштабу має бути більшим за нуль.
sketch-rebind-unknown = В ескізі немає названого тут елемента. Виберіть його заново.
sketch-circle-touches-two = Колу, що торкається кривих, потрібно рівно дві криві. Виберіть дві.
sketch-arc-not-at-end = Дуга має починатися в кінці кривої. Виберіть кінець лінії або дуги.
sketch-value-not-reached = Ескіз не може досягти цього значення: геометрія піддається раніше. Спробуйте значення ближче до поточного або приберіть зв'язок, що тримає геометрію.
sketch-does-not-solve = Ескіз не розв'язується так, як задано. Скасуйте останню зміну або приберіть зв'язок чи розмір, що тримає геометрію.
name-empty = Назва порожня. Введіть назву.
name-taken-here = Назва { $name } тут уже зайнята. Введіть іншу назву.

## qymcad-ops — відмови операцій деталі

array-step-zero = Крок нульовий, тож усі копії стали б в одному місці. Задайте крок.
array-of-one = Масив з одного екземпляра — це саме тіло. Задайте кількість два або більше.
pattern-too-large = Масив із { $asked } екземплярів більший за межу в { $limit }. Зменшіть кількість.
feature-same-body-twice = Те саме тіло вибрано двічі. Виберіть інше тіло.
feature-source-not-part = Джерелом має бути деталь.
feature-source-own-part = Деталь не може брати тіло сама в себе. Виберіть іншу деталь.
piece-of-own-part = Це тіло вже є тілом цієї деталі. Виберіть тіло іншої деталі.
feature-needs-part = Ця операція працює в деталі. Відкрийте деталь або створіть її.
feature-body-of-other-part = Операція читає тіло іншої деталі. Деталь будується лише на власних тілах: виберіть тіло цієї деталі.
feature-record-held = Цей елемент уже тримає інша операція.
feature-change-other-kind = Зміна належить операції іншого виду, ніж ця.
feature-no-profile = Жодної області не вибрано. Вкажіть замкнений контур ескізу.
fill-not-profiled = Ця операція не бере областей.
fill-empty = Жодної області не вибрано. Виберіть хоча б одну область.
split-body-needs-two-pieces = Розділення залишає тіло цілим. Розмістіть площину або грань так, щоб вона перетинала тіло.
stitch-needs-two-sheets = Для зшивання потрібно щонайменше дві поверхні. Виберіть ще одну поверхню.
revolve-axis-square-to-plane = Вісь перпендикулярна до площини ескізу, тож профіль обертався б у власній площині. Виберіть вісь, що лежить у площині ескізу.
sweep-path-in-profile-sketch = Траєкторія лежить в ескізі профілю. Накресліть траєкторію в іншому ескізі, поперек профілю.
loft-needs-two-sections = Лофту потрібно щонайменше два перерізи.
loft-sections-share-sketch = Два перерізи лежать в одному ескізі. Кожен переріз лофта має бути з власного ескізу.
torus-tube-not-under-ring = Радіус трубки має бути меншим за радіус кільця.
delete-piece-alone = Це тіло — власне тіло операції. Видаліть операцію.
delete-piece-last = Це останній шматок, що залишився. Видаліть операцію.
accept-name-not-held = В операції немає названого тут посилання. Виберіть його заново.
datum-axis-direction-zero = Напрямок нульовий. Задайте хоча б одне з X, Y і Z.
datum-axis-points-same = Осі потрібні дві різні точки.
datum-assembly-on-body = У збірці допоміжний елемент будується на грані, ребрі чи вершині її деталі, від базової площини, іншого допоміжного елемента або за значеннями. Оберіть одне з них.
datum-assembly-part-elsewhere = Грань, ребро чи вершина належить деталі поза цією збіркою. Оберіть елемент деталі, вставленої в неї.
datum-placed-from-itself = Датум не можна розмістити від нього самого. Виберіть інше посилання.
datum-base-built-on-it = Допоміжна геометрія не може стояти на тому, що побудовано з неї самої. Виберіть іншу грань, ребро або допоміжний елемент.
rebuild-face-off-profile = Грань не лежить у площині інших областей профілю. Вкажіть грань у цій площині.
rebuild-sketch-off-profile = Області { $sketch } не лежать у площині інших областей профілю. Виберіть області в цій площині.
profile-region-off-plane = Область не лежить у площині інших областей профілю. Виберіть область у цій площині.
rebuild-edge-turned-twice = Одне ребро фаски перевернуто двічі. Переверніть його один раз.
rebuild-edge-set-off-edges = Ребро з власним розміром не входить до ребер операції. Виберіть його в операцію або зніміть його розмір.
rebuild-face-no-outline = Контур грані не замикається в область. Вкажіть іншу грань.
rebuild-face-not-flat = Грань не плоска. Виберіть плоску грань.
hole-recess-not-wider = Поглиблення { $recess } не ширше за отвір { $hole }. Задайте поглиблення ширшим за отвір.
thread-pitch-too-small = Крок { $pitch } замалий.
thread-too-many-turns = Витків забагато: { $turns }, а можна щонайбільше { $limit }. Збільште крок або вкоротіть різьбу.
auger-flight-not-under-pitch = Виток завтовшки { $thickness } не вміщується в крок { $pitch }. Зробіть виток тоншим за крок.
helix-run-outs-past-length = Сходи разом ({ $ends }) довші за різьбу ({ $length }). Вкоротіть сходи або подовжте різьбу.

## qymcad-ops — відмови збірки

connector-anchor-outside-owner = Опору розміщено на геометрії поза її компонентом. Виберіть геометрію самого компонента.
connector-axis-no-direction = Точка не дає напрямку. Виберіть ребро, вісь або грань для осі опори.
joint-connector-taken = Ця опора вже належить іншому з'єднанню. Виберіть інше місце.
joint-outside-active-assembly = Цей компонент поза збіркою, яка редагується. Відкрийте збірку, що містить обидва компоненти, або виберіть компонент усередині цієї.
joint-one-connector = Обидві сторони з'єднання — та сама опора. Виберіть другу.
joint-same-part = Обидві сторони на тому самому компоненті. Виберіть другий компонент.
joint-owner-inside-other = Один компонент стоїть усередині іншого. З'єднуйте компоненти, що стоять поруч.
joint-same-subassembly = Обидва компоненти всередині однієї підзбірки. Відкрийте цю підзбірку й з'єднайте їх там.
joint-as-built-not-finite = Розташування, як воно є, містить число, що не є скінченним. Перемістіть компоненти й спробуйте ще раз.
mate-change-other-kind = Зв'язок не може змінити свій вид. Видаліть його й створіть новий.
width-mate-not-distinct = Дві стінки й деталь між ними мають бути трьома різними місцями.
tangent-mate-needs-faces = Зв'язку «Дотичність» потрібні грані. Виберіть грань кожного компонента.
relation-same-slot = Обидві сторони відношення — той самий рух. Виберіть другий.
relation-needs-one-joint = Це відношення пов'язує два рухи одного з'єднання. Виберіть обидва на тому самому з'єднанні.
relation-needs-two-joints = Це відношення пов'язує рухи двох з'єднань. Виберіть другий на іншому з'єднанні.
relation-slot-not-free = Жорстке з'єднання не має руху, який можна пов'язати. Виберіть з'єднання, що рухається.
relation-needs-turn = Цей рух не є обертанням. Виберіть з'єднання, що обертається.
relation-needs-travel = Цей рух не є ходом. Виберіть з'єднання, що ковзає.
comp-pattern-source-fixed = Джерело масиву не можна змінити. Видаліть масив і створіть новий.
comp-pattern-too-many = Масив із { $count } екземплярів більший за межу в { $limit }. Зменшіть кількість.
external-ref-own-part = Грань належить самій деталі: посилатися нема на що.
external-ref-own-sketch = Ескіз належить самій деталі: посилатися нема на що.
external-ref-exists = Таке посилання вже є.
external-ref-face-not-known = Місце грані, на яку посилаються, невідоме: деталь, на якій вона лежить, не побудовано. Перебудуйте деталь, потім спробуйте ще раз.
external-ref-sketch-not-known = Місце ескізу, на який посилаються, невідоме: компонент, у якому він лежить, не побудовано. Перебудуйте його, потім спробуйте ще раз.
external-ref-edge-not-known = Місце ребра, на яке посилаються, невідоме: деталь, на якій воно лежить, не побудовано. Перебудуйте деталь, потім спробуйте ще раз.
component-placement-not-finite = Розміщення містить число, що не є скінченним. Введіть положення ще раз.
component-clone-part-only = Дублюється лише деталь. Виберіть деталь, а не збірку.
component-already-there = Компонент уже є в цій збірці.
component-after-itself = Компонент не можна розмістити після нього самого.
component-not-sibling = Два компоненти стоять у різних збірках. Виберіть компонент тієї самої збірки.
group-too-few = Виберіть щонайменше два компоненти, щоб згрупувати.
group-parents-differ = Компоненти стоять у різних збірках. Виберіть компоненти однієї збірки.
pull-nothing-moved = Нічого не переміщено.
pull-component-twice = Той самий компонент переміщується двічі за одне перетягування.
mirror-source-no-body = Віддзеркалювати нічого: у ньому немає деталі з тілом. Вкажіть деталь або підзбірку, у якій вона є.
mirror-into-its-source = Компонент не можна віддзеркалити всередину нього самого. Вкажіть збірку поза ним.
mirror-image-placed-by-plane = Це дзеркало підзбірки: воно стоїть там, де його ставить площина. Змініть площину дзеркала.
mirror-apart-one-body = Деталь із кількох тіл віддзеркалюється як окрема деталь лише клонами. Позначте «Створювати клони» або віддзеркальте деталь з одного тіла.
mirror-plane-not-finite = Площина дзеркала містить число, що не є скінченним. Виберіть площину заново.
mirror-pattern-not-laid = Масив компонентів усередині підзбірки не можна покласти в дзеркалі: його вісь ніде не стоїть або його кут — формула, надто глибока, щоб повернути її в інший бік. Виправте вісь чи кут масиву, тоді віддзеркальте знову.
clone-pattern-not-laid = Масив компонентів усередині підзбірки не можна покласти в її копії: його вісь ніде не стоїть. Виправте вісь масиву, тоді знову змініть число копій.

## qymcad-ops — відмови файлів, буфера обміну та пакетів

land-drawing-no-sketch = Кресленик не вдалося розмістити: для нього не створено ескізу.
land-drawing-empty = У кресленику немає жодної кривої.
land-drawing-curve-not-finite = Крива кресленика містить число, що не є скінченним. Файл пошкоджено.
land-rescale-reads-nothing = Цей файл ніщо в моделі не читає, тож масштабувати нічого.
land-import-empty = Файл нічого не приносить.
land-import-tree-broken = Структура файлу не узгоджена: деталь називає батьківський елемент або повторювану деталь, яких у ньому немає.
land-import-solid-missing = Названого тіла у файлі немає.
paste-feature-not-on-face = Операцію сюди не вставити. Виберіть грань, на яку її поставити, потім вставте.
paste-components-none = У буфері обміну немає жодного компонента.
paste-cut-into-itself = Вирізані компоненти не можна вставити в них самих. Виберіть іншу збірку.
paste-geometry-empty = Вставляти нічого: жодної кривої не вибрано.
paste-geometry-not-finite = Місце вставлення містить число, що не є скінченним. Вставте ще раз.
paste-geometry-loose = Скопійована крива називає точку, яку не скопійовано. Копіюйте криві разом із їхніми кінцями.
paste-sketch-not-made = Ескіз для вставлення не вдалося створити.
clip-nothing-picked = Для копіювання нічого не вибрано.
batch-empty = Немає жодного кроку для виконання.
batch-made-step-not-before = Крок читає значення, створене пізнішим кроком.
batch-made-record-missing = Крок називає точку чи криву, яку не створив жоден попередній крок.

## qymcad-rebuild — що називає посилання в повідомленні про нього

rebuild-what-anchor = Місце опори
rebuild-what-axis-edge = Ребро осі
rebuild-what-axis-face = Грань осі
rebuild-what-axis-vertex = Вершина осі
rebuild-vertex = Вершина
rebuild-what-plane-face = Грань площини
rebuild-what-point-vertex = Вершина точки
rebuild-what-projected-edges = Спроєктовані ребра
rebuild-what-projected-face = Спроєктована грань
rebuild-what-reference = Посилання
rebuild-what-sketch-face = Грань ескізу
rebuild-what-fillet-edges = Ребра скруглення
rebuild-what-fillet-vertex = Вершина скруглення
rebuild-what-fillet-face = Опорна грань заокруглення
rebuild-what-chamfer-edges = Ребра фаски
rebuild-what-chamfer-face = Опорна грань фаски
rebuild-what-shell-faces = Грані оболонки
rebuild-what-draft-faces = Грані ухилу
rebuild-what-draft-neutral = Нейтральна площина
rebuild-what-hole-face = Грань отвору
rebuild-what-rim = Ребро краю
rebuild-what-push-face = Грань для зміщення
rebuild-what-removed-faces = Грані для видалення
rebuild-what-thicken-face = Грань потовщення
rebuild-what-up-to-face = Грань, до якої видавлювати
rebuild-what-path-edges = Ребра траєкторії
rebuild-what-cut-face = Грань площини різу
rebuild-what-copied-faces = Грані для копіювання
rebuild-what-offset-faces = Грані для зміщення
rebuild-what-replaced-faces = Грані для заміни
rebuild-what-patch-edges = Ребра заплатки

## qymcad-rebuild — перебудова та її відмови

rebuild-found-by-place = Посилання цієї операції не знайдено за назвою, і його взято за місцем. Перевірте, чи взято ту грань або те ребро, потім прийміть його у властивостях або виберіть заново.
rebuild-contours-lost = Пропущено контурів цієї операції, чиї криві зникли з ескізу: { $lost } з { $asked }; її побудовано з решти. Відкрийте її та виберіть області заново.
rebuild-sketch-seat-lost = Грань або площину цього ескізу не знайдено: ескіз стоїть там, де стояв. Відкрийте його й поставте на іншу грань або площину.
rebuild-rebuilt-otherwise = Тіло { $body } цієї операції тепер виходить інакше, ніж його збережено у файлі: об'єм { $now } мм³, у файлі — { $saved } мм³. Перевірте операцію і те, на чому вона стоїть.
rebuild-saved-body-gone = У файлі збережено тіло { $body } цієї операції ({ $saved } мм³), а операція його більше не створює. Перевірте операцію і те, на чому вона стоїть.
rebuild-body-not-saved = Операція тепер створює тіло { $body } ({ $now } мм³), якого у файлі немає. Перевірте операцію і те, на чому вона стоїть.
rebuild-cache-nothing-derived = Побудованої моделі для збереження ще немає.
rebuild-cache-unwritten = Побудовану модель не вдалося зберегти поруч із проєктом. Наступне відкриття перебудує її, і це займе більше часу.
rebuild-cache-unreadable = Побудовану модель, збережену поруч із проєктом, не вдалося прочитати. Її перебудовано.
rebuild-cache-version = Побудовану модель, збережену поруч із проєктом, записала інша версія ({ $got }). Її перебудовано.
rebuild-cache-other-document = Побудована модель, збережена поруч із проєктом, належить іншому документу. Її перебудовано.
rebuild-cache-body-broken = Тіло побудованої моделі, збереженої поруч із проєктом, пошкоджено. Її перебудовано.
rebuild-body-key-too-large = Операцію { $node } не вдається побудувати: її номер завеликий. Збережіть проєкт і повідомте про проблему.
rebuild-input-gone = Те, що читає ця операція ({ $id }), уже не в документі. Змініть операцію й виберіть його заново.
rebuild-input-other-part = Операція читає тіло іншої деталі (операція { $node }). Деталь будується лише на власних тілах: виберіть тіло цієї деталі.
rebuild-no-part-body = У деталі тут ще немає тіла, з яким могла б працювати ця операція. Почніть з операції, що створює тіло.
rebuild-input-not-built = Тіло, яке читає ця операція, не побудовано (операція { $node }). Спочатку виправте ту операцію.
rebuild-not-repeatable = Масив не може повторити операцію { $node }: вона не будує тіла. Вкажіть операції, які будують тіло: отвір, виріз, бобишку.
rebuild-part-has-no-body = Деталь, яку повторює ця копія, не має тіла (деталь { $part }). Спочатку виправте ту деталь.
rebuild-datum-not-placed = Датум, який читає ця операція, не вдалося розмістити ({ $datum }). Спочатку виправте цей датум.
rebuild-part-not-placed = Деталь, з якої спроєктовано ребро ({ $part }), ніде не стоїть у цій збірці: { $why }
rebuild-edge-not-round = Ребро не є колом. Виберіть кругле ребро.
rebuild-chord-at-vertices = Заокруглення за хордою не приймає радіуси у вершинах. Заокругліть за радіусом або приберіть радіуси у вершинах.
rebuild-legs-with-law = Заокруглення двома катетами кладе кожен катет одним розміром уздовж кожного ребра: воно не бере радіусів у вершинах, у точках чи ребер, хорди, повного заокруглення й відрізка ребра. Заокругліть рівними катетами або приберіть їх.
# A fillet refusal: radii of edges with a chord or radii at vertices.
rebuild-edge-radii-mixed = Заокруглення, ребрам якого задано власні радіуси, не приймає хорду й радіуси у вершинах і точках. Зніміть «Радіус у кожного ребра» або заокругліть за радіусом і приберіть радіуси у вершинах і точках.
# A refusal of a fillet whose span of each edge ends where it starts or before it.
rebuild-span-backwards = Ділянка кожного ребра заокруглення закінчується там, де починається, або раніше: поставте кінець далі початку.
# A refusal of a partial fillet whose edge is given a span of its own twice.
rebuild-edge-span-twice = Ребру заокруглення свою ділянку задано двічі: залиште одну.
# A fillet refusal: one edge given a radius of its own twice.
rebuild-edge-radius-twice = Одному ребру заокруглення власний радіус задано двічі. Задайте йому один радіус.
# A refusal of a chamfer whose edge is in two sets of a size of their own.
rebuild-edge-size-twice = Одне ребро фаски входить у два набори з власним розміром. Залиште його в одному наборі.
rebuild-point-off-edges = Точка заокруглення стоїть на ребрі, яке воно не заокруглює. Виберіть це ребро в заокруглення або приберіть точку.
rebuild-points-at-one-share = Дві точки заокруглення стоять в одному місці ребра. Зсуньте одну з них або приберіть її.
rebuild-face-not-round = Грань не дає осі: це не циліндр, не конус, не сфера і не тор. Виберіть круглу грань.
rebuild-axis-points-meet = Дві точки осі стоять в одному місці. Виберіть дві різні точки.
rebuild-contour-not-region = Вибраний контур ({ $contour }) за нинішнього положення кривих не обмежує жодної області. Замкніть контур або виберіть інший.
rebuild-contour-not-chain = Криві контуру ({ $contour }) не йдуть кінець до кінця. З'єднайте їхні кінці.
rebuild-curve-unreadable = Кривій ескізу ({ $curve }) бракує точки або вона не має розміру. Видаліть її або накресліть заново.
rebuild-no-lone-points = В ескізі немає окремої точки, де поставити отвір. Накресліть точку в ескізі.
rebuild-no-contour = Операція не бере контуру. Виберіть замкнений контур ескізу.
rebuild-sketch-not-placed = Площину ескізу ({ $sketch }) не вдалося розмістити. Відкрийте ескіз і виберіть його площину заново.
rebuild-import-not-read = Імпортований файл ({ $source }) не прочитано. Перебудуйте модель.
rebuild-import-format = Імпортований файл ({ $source }) має формат, що не містить точних тіл. Імпортуйте його як сітку.
rebuild-solid-not-in-file = Тіл у файлі: { $solids }, і тіла { $solid } серед них немає. Імпортуйте файл ще раз.
rebuild-mesh-piece-unread = Сітку імпортованого файлу ({ $source }) не вдалося прочитати. Імпортуйте файл ще раз.
rebuild-pattern-too-large = Масив із { $asked } екземплярів більший, ніж будує програма. Зменшіть кількість.
rebuild-parcel-lost = Частину перебудови, що йшла у фоні, втрачено. Її буде побудовано знову під час наступної перебудови.
rebuild-anchor-not-placed = Опору не вдалося розмістити на її геометрії ({ $connector }). Змініть опору й виберіть її місце заново.
rebuild-mate-not-solvable = Цей зв'язок не може виконатися між поверхнями, які він називає ({ $mate }). Виберіть інші грані.
rebuild-foreign-face-unheld = Ескіз ({ $sketch }) стоїть на грані іншої деталі, а посилання на цю грань прибрано. Виберіть площину ескізу заново.
rebuild-foreign-edge-unheld = Вісь { $node } іде по ребру іншої деталі, а посилання на це ребро прибрано. Виберіть вісь заново.
rebuild-foreign-face-read-unheld = { $node } читає грань іншої деталі, а посилання на цю грань прибрано. Виберіть грань заново.
rebuild-foreign-face-read-unplaced = { $node } читає грань іншої деталі, а положення однієї з двох деталей невідоме.
rebuild-foreign-body-unheld = { $node } бере тіло іншої деталі як інструмент, а посилання на це тіло прибрано. Виберіть тіло знову.
rebuild-foreign-body-unplaced = { $node } бере тіло іншої деталі як інструмент, а місце однієї з двох деталей невідоме. Розташуйте обидві деталі, тоді перебудуйте.
rebuild-foreign-sketch-unheld = { $node } будується за ескізом іншої деталі, а посилання на цей ескіз прибрано. Виберіть ескіз заново.
rebuild-foreign-sketch-unplaced = { $node } будується за ескізом іншої деталі, а положення однієї з двох деталей невідоме або взято ескізи двох інших деталей. Розмістіть обидві деталі або візьміть ескізи однієї деталі.
rebuild-foreign-edge-unplaced = Вісь { $node } іде по ребру іншої деталі, чиє місце у збірці ще невідоме. Розставте обидві деталі й перебудуйте.

## qymcad-notice — що кажуть, коли перебудова закінчується

rebuild-panicked = Перебудова зупинилася на внутрішній помилці. Модель показано такою, як була. Збережіть проєкт і повідомте про проблему.
rebuild-not-run = Перебудова не відбулася: { $why }
rebuild-node-failed = Операцію не побудовано: { $why }
rebuild-nodes-failed = { $count ->
    [one] { $count } операцію не побудовано. Червона на стрічці пояснює чому.
    [few] { $count } операції не побудовано. Червоні на стрічці пояснюють чому.
   *[other] { $count } операцій не побудовано. Червоні на стрічці пояснюють чому.
}
rebuild-found-by-place-count = Посилань знайдено за місцем, а не за назвою: { $count }. Перевірте результат.
# A fault: a grounded part lies inside a sub-assembly a joint moves; $part is its name.
asm-grounded-inside-moving = { $part } закріплено, але вона лежить усередині підзбірки, яку рухає з'єднання: відносно сусідів вона стоїть, а разом із підзбіркою рухається. Щоб вона стояла у світі, закріпіть саму підзбірку.
# Said when the rebuild of an edit stopped on an internal fault and the edit was taken back.
session-rebuild-failed-undone = Перебудова зупинилася на внутрішній помилці, «{ $what }» прибрано. Повернути можна через «Повторити»; збережіть проєкт і повідомте про проблему.

## qymcad-session — завдання, файли й буфер обміну

session-op-done = Готово: { $what }
session-projection-ties-dropped = Ребро, спроєктоване в { $name }, стало кривою іншого виду. До неї не підходять і тому зняті: { $ties }. Якщо вони потрібні, поставте на криву нові.
session-undone = Скасовано: { $what }
session-redone = Повторено: { $what }
session-sketch-undo-floor = В історії ескізу раніших кроків немає. Щоб скасувати кроки до нього, завершіть ескіз
session-context-left = Підзбірки, яка редагувалася, більше немає. Редагування триває у збірці над нею.
session-context-left-part = Деталі, яка редагувалася, більше немає. Редагування триває у збірці над нею.
session-context-gone = Цього компонента більше немає в документі.
session-context-not-here = Цей компонент не стоїть безпосередньо у збірці, яка редагується. Спочатку відкрийте збірку, у якій він стоїть.
session-context-at-root = Верхню збірку вже відкрито: виходити нікуди.
session-copy-no-shape = Деталь ще не має точної форми: дочекайтеся перебудови і ввезіть її знову.
session-copy-busy = Ядро зайняте: ввезіть деталь знову за мить.
session-copy-kernel-refused = Ядру не вдалося скопіювати форму деталі.
session-sketch-edited = Редагувати ескіз
session-clip-node = Операцію скопійовано
session-clip-geometry = Скопійовано кривих: { $count }
session-clip-geometry-cut = Вирізано кривих: { $count }
session-exported = Тіл або кривих записано в { $file }: { $count }
session-files-written = Записано файлів: { $count } -> { $folder }
session-ledger-unwritten = Список записаних файлів не збережено в { $folder }: під час наступного запису програма запитає про ці файли як про змінені поза нею.
session-files-not-all = { $why } До нього записано файлів: { $written } з { $count }.
session-export-left-out = Пропущено тіл у { $file }: { $count } — у сітки немає точної форми. Експортуйте їх у формат сітки.
session-export-nothing = У цьому форматі записувати нічого: немає видимого тіла, тіла з точною формою чи кривої.
session-drawing-written = { $format } -> { $file }
session-recovery-looking = Пошук незбереженої роботи…
session-recovery-discarding = Відкидання незбереженої роботи…
session-autosave-removing = Видалення автозбереження…
session-file-not-imported = Файли { $format } не імпортуються: проєкт відкривається через Файл -> Відкрити проєкт…, а виріб вставляється з Бібліотеки виробів.
session-file-not-exported = Вибране не можна записати як { $format }. Виберіть інший формат.
session-file-named-taken = Файл { $path } уже є. Щоб записати поверх нього, виберіть його за повним ім'ям або введіть інше ім'я.
session-pending-nothing = Жоден імпорт не чекає відповіді.
session-pending-other-answer = Відповідь не підходить до запитання імпорту. Дайте відповідь на поставлене запитання.
session-import-running = Читання файлу…
session-drawing-definitions-only = Кресленик нічого не розміщує, а лише визначає блоки, тож показано самі блоки.
session-classify-running = Підрахунок поверхонь сітки…
session-draw-copy-running = Відмальовування копії деталі…
session-derive-running = Розрахунок шляху…
session-part-saving = Збереження виробу в бібліотеку…
session-part-reading = Читання виробу з бібліотеки…
session-part-saved = Виріб «{ $title }» збережено в бібліотеку
session-trial-running = Розрахунок попереднього перегляду…

## qymcad-io — відмови файлів

io-not-this-format = Файл не є файлом { $format }. Перевірте, чи розширення відповідає вмісту.
io-not-read-here = Файл { $format } тут не читається. Відкрийте його командою для файлів цього виду.
io-not-written-here = Файл { $format } тут не записується. Скористайтеся командою для файлів цього виду.
io-truncated = Файл { $format } закінчується раніше, ніж те, що він оголошує: його обрізано. Отримайте цілу копію файлу.
io-broken = Файл { $format } не містить того, що вимагає його формат ({ $at }). Файл пошкоджено.
io-not-finite = Файл { $format } містить число, що не є скінченним ({ $at }). Файл пошкоджено.
io-index-out-of-range = Файл { $format } посилається на елемент, якого в ньому немає ({ $at }). Файл пошкоджено.
io-too-deep = Файл { $format } вкладено глибше ніж на { $limit } рівнів. Такий глибокий файл програма не читає.
io-too-many = У файлі більше { $what }, ніж бере програма: щонайбільше { $limit }.
io-empty = У файлі { $format } немає нічого, що можна намалювати.
io-unknown-unit = Файл { $format } називає одиницю, якої програма не знає: «{ $word }».
io-side-file-outside = Потрібний йому файл «{ $name }» лежить поза його текою, тож його не прочитано. Покладіть його поруч із файлом.
io-side-file-missing = Потрібного йому файлу «{ $name }» поруч не знайдено. Покладіть його в ту саму теку й відкрийте файл ще раз.
io-mesh-refused = Сітку файлу не взято: { $why }
io-tree-broken = Структура моделі не узгоджена в елементі { $node }: { $why }
io-document-refused = Проєкт не прочитано: { $why }
io-empty-over-full = Файл на диску містить роботу (записів: { $count }), і поверх нього записався б порожній документ. Нічого не записано.
io-disk = Диск відмовив: { $why }
io-schema-refused = Проєкт не відкрито: { $why }
upgrade-newer = Файл створено новішою версією програми (формат файлу { $schema }; ця версія читає формати до { $current }). Відкрийте його в тій версії або оновіть програму.
upgrade-older = У файлі вказано формат { $schema }, раніший, ніж писала будь-яка випущена версія програми (найраніший, що читається, — { $earliest }). Файл пошкоджений або створений іншою програмою.
upgrade-not-text = Проєкт формату { $schema } пошкоджений: його документ не є текстом.
upgrade-unreadable = Проєкт формату { $schema } не прочитано: { $detail }
upgrade-broken = Проєкт формату { $schema } пошкоджений: запис { $record } посилається на те, чого в ньому немає.
upgrade-brought = Проєкт збережено попередньою версією програми (формат файлу { $from }) і приведено до формату { $to }. Під час збереження його буде записано в новому форматі.
upgrade-brought-left-out = Проєкт збережено попередньою версією програми (формат файлу { $from }) і приведено до формату { $to }. Частина збереженого не має місця в цій версії і не перенесена: { $left }.
upgrade-left-body-name = імена тіл: { $count }
upgrade-left-body-without-step = тіла із сітки без кроку, який їх будує: { $count }
upgrade-left-step-without-body = кроки, що читають видалене тіло, елемент побудови або деталь: { $count }
upgrade-left-step-without-profile = кроки, чиї контури ескізу видалено: { $count }
upgrade-left-dimension = розміри ескізу нульової величини або поза допустимим: { $count }
upgrade-left-formula = формули, які ця версія не читає (їхні числа збережено): { $count }
upgrade-left-formula-without-place = формули чисел, яким тепер немає місця: { $count }
upgrade-left-value-name = імена значень, яких немає або які вже зайняті: { $count }
upgrade-left-param-name = параметри, чиє ім'я не може читати формула: { $count }
upgrade-left-point-at-vertex = точки побудови на вершині, залишені на місці: { $count }
upgrade-left-projection-without-body = проєкції видаленого тіла, їхні криві збережено: { $count }
upgrade-left-projection-of-later-body = проєкції тіла, побудованого після їхнього ескізу, їхні криві збережено: { $count }
upgrade-left-pattern-without-source = масиви ескізу, чиї вихідні криві видалено, їхні копії збережено: { $count }
upgrade-left-figure-without-curves = фігури ескізу, чиї точки або криві видалено, їхні інші криві збережено: { $count }
upgrade-left-sketch-without-face = ескізи на видаленій грані, покладені на XY: { $count }
upgrade-left-placed-mark = позначки посилань, знайдених за місцем: { $count }
upgrade-left-assembly-record = з'єднувачі, з'єднання, спряження та посилання на видалене: { $count }
io-spot-whole = файл загалом
io-spot-element-at = { $kind } { $number }, байт { $offset }
io-spot-item-at = елемент { $item } у «{ $kind } { $number }», байт { $offset }
io-spot-element-on-line = { $kind } у рядку { $line }
io-spot-named = { $kind } «{ $name }»
io-spot-line = рядок { $line }
io-spot-byte = байт { $offset }
io-spot-element = { $kind } { $number }
io-spot-entry = запис «{ $name }»
io-element-vertex = вершина
io-element-transform = перетворення
io-element-model-part = частина моделі
io-element-triangle = трикутник
io-element-accessor = аксесор
io-element-node = вузол
io-element-buffer = буфер
io-element-object = об'єкт
io-element-component = компонент
io-element-constellation = сузір'я
io-element-header = заголовок
io-element-curve = крива
io-count-pieces = шматків і розміщень
io-count-triangles = трикутників
io-count-curves = кривих
io-count-bytes = байтів в одному записі
io-tree-parent-not-before = його батьківський елемент не стоїть перед ним
io-tree-repeat-not-a-piece = елемент, який він повторює, не стоїть перед ним або не має форми
io-tree-colours-mismatched = кількість кольорів ({ $colours }) не збігається з кількістю трикутників ({ $triangles })

## qymcad-kernel-port, qymcad-occt — бібліотека геометрії

# A refusal of the kernel: the operation that refused, then why.
kernel-refused-in = { $op }: { $why }
kernel-op-process-start = Запуск програми
kernel-op-exchange-read = Читання файлу
kernel-op-exchange-write = Запис файлу
kernel-hole-wider-than-face = Отвір { $diameter } ширший за грань ({ $face }). Зменште отвір.
kernel-auger-outer-not-above-shaft = Зовнішній діаметр { $outer } не більший за вал ({ $shaft }). Збільште зовнішній діаметр.
kernel-thread-not-of-face = Різьба { $nominal } не підходить до грані { $face }. Виберіть розмір за гранню або грань за розміром.
kernel-thread-too-deep = Глибина витка { $depth } мм не менша за радіус { $radius } мм: для Ø{ $dia } крок { $pitch } завеликий
kernel-thread-longer-than-face = Різьба завдовжки { $length } мм довша за циліндр ({ $face } мм). Вкоротіть різьбу
kernel-built-without-exceptions = Ця версія програми не вміє перехоплювати невдалу операцію моделювання, і одна погана форма закрила б її з незбереженою роботою. Встановіть офіційну версію QymCAD.

## qymcad-scene — чому елемент не показано

scene-hidden-gone = Не показано: його більше немає в моделі.
scene-hidden-not-built = Не показано: його ще не побудовано, або його операція не вдалася.
scene-hidden-empty = Не показано: тіло порожнє.
scene-hidden-consumed = Не показано: це тіло ввібрала пізніша операція.
scene-hidden-suppressed = Не показано: його операцію вимкнено.
scene-hidden-past-bar = Не показано: його операція стоїть нижче лінії відкочування.
scene-hidden-edited-away = Не показано, поки редагується операція, з якої його побудовано.
scene-hidden-component-hidden = Не показано: компонент, у якому воно стоїть, приховано.
scene-hidden-outside-context = Не показано: воно поза компонентом, що редагується.
scene-hidden-while-sketching = Не показано, поки відкрито ескіз.
scene-hidden-by-hand = Приховано. Поставте його позначку в дереві, щоб показати.
scene-hidden-used-by-operation = Приховано: за ним зроблено операцію. Поставте його позначку в дереві, щоб показати.
scene-hidden-outlines-off = Не показано: ескізи в 3D-вигляді вимкнено.
scene-hidden-cut-away = Не показано: переріз відсікає його повністю.
scene-hidden-no-place = Воно не має місця в просторі, де його можна показати.
scene-hidden-aside-for-add-on = Не показано, поки йде робота в іншому розділі. Натисніть його кнопку на панелі шляху ще раз, щоб повернутися до CAD.

## qymcad-select — що виходить із вибору

select-dropped-gone = Вибраного елемента більше немає в моделі, і він вийшов із вибору.
select-dropped-not-built = Вибраний елемент не побудовано (його операцію вимкнено або вона нижче лінії відкочування), і він вийшов із вибору.
select-dropped-split = Вибраний елемент розділено на шматки, і він вийшов із вибору. Виберіть потрібний шматок.
select-dropped-merged = Вибрана грань злилася із сусідньою і вийшла з вибору.
select-dropped-rejoined = Вибраний шматок розрізаної грані знову цілий і вийшов із вибору.
select-dropped-unnamed = Вибраний елемент більше не вдається знайти в моделі, і він вийшов із вибору.
select-left-by-tool = { $count ->
    [one] { $count } вибраний елемент не підходить цьому інструменту, і його пропущено.
    [few] { $count } вибрані елементи не підходять цьому інструменту, і їх пропущено.
   *[other] { $count } вибраних елементів не підходять цьому інструменту, і їх пропущено.
}

## qymcad-threads

threads-no-service-started = Програмі не вдалося запустити одне зі своїх фонових завдань. Закрийте інші програми, щоб звільнити пам'ять, і запустіть QymCAD ще раз.

## qymcad — вікно програми

app-name = QymCAD
commands-search = Пошук команд
file-filter = Файли { $name }
recovery-title = Знайдено незбережену роботу
recovery-offer = Знайдено роботу, яку не збережено в сесії, що несподівано завершилася: { $path }. Відкрийте її, щоб продовжити, або відкиньте.
recovery-open = Відкрити
recovery-discard = Відкинути

## qymcad-doc - faults of a document, refusals of its structure and values, and of a project file

# A fault of a document, listed when a project file or a change would break it.
fault-id-mismatch = Елемент зберігається під чужим номером.
fault-id-twice = Два елементи мають один номер.
fault-dangling = Елемент посилається на інший елемент, якого немає в документі.
fault-elsewhere-in-sketch = Елемент ескізу посилається на елемент іншого ескізу.
fault-dimension-mismatch = Зв'язок і його значення не узгоджуються: розмір не має значення або значення має зв'язок, що не є розміром.
fault-figure-frame = Кривої каркаса фігури немає серед кривих цієї фігури.
fault-spline-too-short = Сплайн має { $found ->
    [one] { $found } вузол
    [few] { $found } вузли
    [many] { $found } вузлів
   *[other] { $found } вузла
}, а потрібно щонайменше два.
fault-offset-dimension = Розмір, що задає еквідистанту, не є відстанню між кривими.
fault-contour-loop = Контур через навколишні контури опиняється всередині самого себе.
fault-free-contour-broken = Криві вільного контуру не сходяться в контур.
fault-holder-nodes = Ескіз, допоміжний елемент або масив компонентів має належати рівно одній операції стрічки. Операцій, яким він належить: { $found }.
fault-timeline-order = Порядок стрічки не перелічує кожну операцію рівно один раз.
fault-reads-later = Елемент читає інший елемент, що стоїть на стрічці пізніше.
fault-body-in-assembly = Операція, що створює або змінює тіло, належить збірці, а збірка не має власних тіл.
fault-name-misfiled = { $count ->
    [one] { $count } назву грані або ребра записано
    [few] { $count } назви граней або ребер записано
    [many] { $count } назв граней або ребер записано
   *[other] { $count } назви граней або ребер записано
} під хибним номером.
fault-absorption-dangling = Таблиця назв граней і ребер записує злиття назв, яких у ній немає: { $count ->
    [one] { $count } назва
    [few] { $count } назви
    [many] { $count } назв
   *[other] { $count } назви
}.
fault-name-unknown = Посилання містить назви граней або ребер, яких документ не знає: { $count ->
    [one] { $count } назва
    [few] { $count } назви
    [many] { $count } назв
   *[other] { $count } назви
}.
fault-query-too-deep = Посилання вкладено надто глибоко: глибина { $depth }, а програма читає щонайбільше { $limit }.
fault-not-finite = Збережене число не є скінченним.
fault-param-name-twice = Два параметри мають однакову назву.
fault-limits-crossed = Нижня межа руху з'єднання стоїть вище за верхню.
fault-palette-unsound = Кольори трикутників деталі називають колір, якого немає в її палітрі, або палітра завелика.
fault-root-count = Документ має одну верхню збірку, а цей має їх { $found }.
fault-root-not-assembly = Верхній компонент — деталь, а не збірка.
fault-parent-loop = Компонент через навколишні компоненти опиняється всередині самого себе.
fault-tree-too-deep = Компоненти вкладено на { $found } рівнів; документ допускає не більше 256.
fault-parent-not-assembly = Компонент стоїть у деталі. Компоненти стоять лише у збірках.
fault-of-joint-use = Опору, створену для одного з'єднання або одного зв'язку «Ширина», має використовувати рівно один із них. З'єднань і зв'язків, що її використовують: { $found }.
fault-joint-same-connector = З'єднання з'єднує опору саму з собою.
fault-group-too-few = Зв'язок «Група» має { $found ->
    [one] { $found } компонент
    [few] { $found } різні компоненти
    [many] { $found } різних компонентів
   *[other] { $found } різного компонента
}, а потрібно щонайменше два.
fault-width-not-distinct = Дві стінки й деталь між ними у зв'язку «Ширина» не є трьома різними опорами.
fault-relation-slots-same = Відношення пов'язує рух сам із собою.
fault-relation-joints = Відношення пов'язує рухи одного з'єднання там, де його вид пов'язує два з'єднання, або навпаки.
fault-pattern-parent = Вихідний компонент або копія масиву компонентів стоїть не в збірці цього масиву.
fault-pattern-source = Вихідний компонент масиву — верхня збірка.
fault-pattern-copies = Копії масиву компонентів повторюються або містять вихідний компонент.
fault-pattern-count = Масив компонентів має { $found ->
    [one] { $found } копію
    [few] { $found } копії
    [many] { $found } копій
   *[other] { $found } копії
}, а за його кількістю потрібно { $expected }.
fault-external-own-source = Посилання на іншу деталь читає геометрію тієї деталі, якій належить саме посилання.

# Why a project file was not read.
file-not-finite = Файл проєкту містить число, що не є скінченним: { $at }. Файл пошкоджено.
file-value-out-of-range = Файл проєкту містить значення поза допустимим: { $at }: { $limit }. Файл пошкоджено.
file-too-deep = Файл проєкту вкладено надто глибоко в { $at }: програма читає глибину щонайбільше { $limit }.
file-broken = Файл проєкту не узгоджений: { $count ->
    [one] знайдено { $count } помилку
    [few] знайдено { $count } помилки
    [many] знайдено { $count } помилок
   *[other] знайдено { $count } помилки
}. Файл пошкоджено.
file-unreadable = Файл не є проєктом цієї програми або пошкоджений: { $detail }

# A change refused because the document after it would not hang together.
refused-would-break-document = Зміну не зроблено: вона зламала б документ ({ $count ->
    [one] { $count } помилка
    [few] { $count } помилки
    [many] { $count } помилок
   *[other] { $count } помилки
}). Збережіть проєкт і повідомте про проблему.

# A fault of the program found while a change is made.
edit-id-taken = Елемент додано під номером { $id }, який уже має інший елемент. Нічого не змінено. Збережіть проєкт і повідомте про проблему.

# The step name of undo when a component is saved to the library as a document of its own.
op-save-subtree = Зберегти компонент у бібліотеку

# A reference whose geometry was not found, picked with no place to tell.
ref-not-found = { $what }: геометрію не знайдено. Виберіть її заново.
# A reference that matched several elements where it names one.
ref-many-found = { $what }: замість одного знайдено елементів: { $count }. Виберіть заново.
# A reference whose geometry was not found, with where it stood when it was picked.
ref-lost-was-at = { $what }: геометрію не знайдено. Під час вибору вона стояла в точці X { $x }, Y { $y }, Z { $z }. Виберіть її заново.

# Refusals of the structure of the document.
structure-cycle = Компонент не можна перенести в нього самого або в компонент усередині нього. Виберіть іншу збірку.
structure-part-target = Деталь не містить компонентів. Виберіть збірку.
structure-past-the-bar = Так довелося б читати те, що стоїть за рискою відкату, або винести за неї побудоване. Перемістіть риску в кінець і повторіть.
structure-root = Верхню збірку не можна перемістити чи видалити.
structure-in-use = { $count ->
    [one] Цей елемент використовує { $count } інший елемент.
    [few] Цей елемент використовують { $count } інші елементи.
    [many] Цей елемент використовують { $count } інших елементів.
   *[other] Цей елемент використовують { $count } іншого елемента.
} Видаліть його разом із залежними або спершу приберіть ці використання.
structure-order-breaks-inputs = За такого порядку операція стала б раніше за те, що вона читає. Виберіть інше місце.
structure-gone = Цього елемента вже немає в документі.

# Refusals of the table of names of faces and edges: faults of the program.
topo-name-collision = Двом граням або ребрам дано одну назву, і посилання на них стало б неоднозначним. Збережіть проєкт і повідомте про проблему.
topo-name-misfiled = Назву грані або ребра записано під хибним номером. Збережіть проєкт і повідомте про проблему.

# Refusals of values and parameters.
value-gone = Цього значення вже немає в документі: його елемент видалено.
value-limits-crossed = Нижня межа { $min } стоїть вище за верхню межу { $max }. Задайте нижню межу меншою за верхню.
value-drive-outside-limits = Значення лежить поза межами цього руху, від { $min } до { $max }. Введіть значення в цих межах або змініть межі.
value-name-taken = Назву «{ $name }» уже дано іншому значенню. Виберіть іншу назву.
value-name-without-value = «{ $name }» не має значення. Задайте значення або використайте іншу назву.
value-param-keeps-name = Параметр «{ $name }» не може втратити назву: назва і є параметром. Видаліть параметр.
value-reads-itself = Формула повертається до самої себе: { $chain }. Запишіть її через інші назви.

# Why an item has no place in space.
world-item-gone = Цього елемента вже немає в документі, тож він не має місця в просторі.
world-no-owner = Цей елемент не належить жодній операції стрічки, тож він не має місця в просторі.
world-parent-loop = Компоненти навколо цього елемента стоять один в одному по колу, тож він не має місця в просторі. Документ пошкоджено.

## qymcad-value - refusals of a formula, a name and a range

# A formula typed in a value field.
error-expr-bad-number = «{ $what }» — не число
error-expr-comma = Кома тут не відокремлює ні дробову частину, ні аргументи функції: пишіть 1.5 або 1,5
error-expr-unit-of-other-quantity = «{ $what }» не підходить до цієї величини: довжина — у mm, cm, m або in, кут — у deg

# A name typed for a value or a parameter.
ident-empty = назва порожня: введіть назву
ident-bad-start = назва не може починатися з «{ $found }»: почніть її з літери
ident-bad-char = назва не може містити «{ $found }»: використовуйте літери, цифри та _

# A number outside the range of its field.
value-below-min = значення має бути не менше за { $min }
value-above-max = значення має бути не більше за { $max }

## qymcad-math - how a calculation ended

# A system of equations with no answer: a fault of the program, not of the model.
math-linalg-not-positive-definite = Розрахунок не дав відповіді: рівняння не мають єдиного розв'язку. Повідомте про проблему.
math-linalg-not-finite = Розрахунок не дав відповіді: вхідне число не є скінченним. Повідомте про проблему.
math-linalg-singular = Розрахунок не дав відповіді: рівняння надто тісно залежать одне від одного. Повідомте про проблему.
math-linalg-mismatched = Розрахунок не дав відповіді: таблиця чисел { $first-rows } x { $first-columns } не пасує до таблиці { $second-rows } x { $second-columns }. Повідомте про проблему.

# An iterative calculation: how it ended.
math-lm-converged = Розрахунок зійшовся.
math-lm-steps-spent = Розрахунок використав усі кроки й не зійшовся. Результат — найближчий із досягнутих.
math-lm-out-of-time = Розрахункові забракло часу. Результат — найближчий із досягнутих.
math-lm-not-finite = Розрахунок натрапив на число, що не є скінченним, і зупинився. Повідомте про проблему.
math-lm-mismatched = Розрахунок зупинився: очікувалося чисел { $first-rows } x { $first-columns }, а дано { $second-rows } x { $second-columns }. Повідомте про проблему.

## qymcad-solver - what the assembly and the sketch come to when they are solved

# The verdict of the assembly.
assembly-held = Усі з'єднання виконано.
assembly-not-held = Не всі з'єднання виконано: компоненти розходяться на { $residual }. Вони залишаються там, де стояли. Знайдіть з'єднання або зв'язки, що суперечать одне одному.
assembly-stuck = Збірку не вдалося розв'язати: розрахунок дійшов до чисел, що не є скінченними. Компоненти залишаються там, де стояли.

# What became of a component dragged with the pointer.
assembly-pull-moved = Компонент переміщено.
assembly-pull-held = З'єднання тримають компонент на місці: жоден вільний рух не наближає його.
assembly-pull-grounded = Компонент закріплено на місці. Звільніть його, щоб перетягнути.
assembly-pull-unknown-body = Перетягуваного компонента немає у збірці, що розв'язується.

# What of the assembly is left out of the solve; the rest is solved.
assembly-refused-unknown-body = З'єднання або зв'язок «Ширина» називає компонент, якого немає у збірці. Його не враховано.
assembly-refused-one-body = Усі сторони з'єднання або зв'язку «Ширина» лежать на одному компоненті. Його не враховано. Виберіть другий компонент.
assembly-refused-not-of-slot = З'єднанню задано значення або межу для руху, якого його вид не має. Значення не враховано.
assembly-refused-loose-relation = Відношення називає з'єднання, що не розв'язується, або рух, якого з'єднання не має. Відношення не враховано.
assembly-refused-duplicate-body = Один компонент задано двічі. Другий не враховано.

# The verdict of the sketch.
sketch-solved = Усі зв'язки виконано.
sketch-not-solved = Не всі зв'язки виконано: геометрія розходиться на { $residual }. Приберіть зв'язок або розмір, що суперечить іншим.
sketch-out-of-time = Ескізу забракло часу: { $count ->
    [one] { $count } його частину не розв'язано
    [few] { $count } його частини не розв'язано
    [many] { $count } його частин не розв'язано
   *[other] { $count } його частини не розв'язано
} до кінця. Геометрія — найближча з досягнутих.

# Why a part of the sketch has no answer; it is left as it stood.
sketch-part-not-finite = Частина ескізу дійшла до чисел, що не є скінченними, і залишилася як була.
sketch-part-radius-not-positive = Радіус вийшов нульовим або від'ємним, і ця частина ескізу залишилася як була. Змініть розмір або зв'язок, що його зменшує.
sketch-part-unwound = Частину ескізу не вдалося розв'язати, вона залишилася як була. Решту ескізу розв'язано.

# What of the sketch is left out of the solve.
sketch-refused-unknown-point = Зв'язок називає точку, якої немає в ескізі. Зв'язок не враховано.
sketch-refused-no-radius = Зв'язку потрібен радіус кола, яке його не має. Зв'язок не враховано.
sketch-refused-unreadable-spline = Зв'язок називає сплайн, що має менше двох вузлів. Зв'язок не враховано.
sketch-refused-duplicate-point = Одну точку задано двічі. Другу не враховано.
sketch-refused-duplicate-radius = Радіус одного кола задано двічі. Другий не враховано.
sketch-refused-radius-without-point = Радіус не має точки центру в ескізі. Його залишено як є.
sketch-refused-point-not-finite = Координати точки не є скінченними числами. Точку не враховано разом з усіма зв'язками на ній.

## qymcad-curve2 - refusals of contours, regions, splines, offsets and text

# A chain of curves that should close into a contour.
curve-contour-no-edges = Контур не має кривих.
curve-contour-not-finite = Крива { $edge } контуру містить число, що не є скінченним, або не має розміру.
curve-contour-whole-among-others = Крива { $edge } замкнена сама на себе і не має кінців, щоб з'єднатися з іншими кривими контуру. Зробіть її окремим контуром.
curve-contour-gap = Кінець кривої { $edge } стоїть за { $gap } від початку наступної. З'єднайте їхні кінці.
curve-contour-not-closed = Область біля кривої { $edge } не замикається там, де криві сходяться. Посуньте криві, що там сходяться, або накресліть їх знову.

# A curve left out when the regions of a sketch are found.
curve-region-curve-not-finite = Крива містить число, що не є скінченним, або не має розміру, і не входить до областей.
curve-region-curve-out-of-range = Крива лежить надто далеко від початку координат і не входить до областей. Перенесіть її ближче до початку координат.
curve-region-curve-too-small = Крива така мала, що зводиться до точки, і не входить до областей.

# A spline that cannot be made.
curve-spline-too-few-poles = Сплайну потрібно щонайменше чотири керуючі точки, а цей має { $poles }.
curve-spline-knot-count = Сплайн має { $knots ->
    [one] { $knots } вузол параметра
    [few] { $knots } вузли параметра
    [many] { $knots } вузлів параметра
   *[other] { $knots } вузла параметра
}, а їх має бути на чотири більше, ніж керуючих точок. Сплайн пошкоджено.
curve-spline-not-finite = Вузол параметра або керуюча точка сплайна не є скінченним числом. Сплайн пошкоджено.
curve-spline-knots-decrease = Вузол параметра { $at } сплайна менший за попередній. Сплайн пошкоджено.
curve-spline-unclamped = Сплайн не починається й не закінчується у своїх крайніх керуючих точках. Сплайн пошкоджено.
curve-spline-knot-repeated = Внутрішній вузол параметра { $at } сплайна повторюється чотири рази або більше, і крива розірвалася б у цьому місці. Сплайн пошкоджено.
curve-spline-too-few-nodes = Сплайну через вузли потрібно щонайменше два вузли, а цей має { $nodes }.
curve-spline-not-closed = Сплайн має бути замкненим, але не повертається до свого початку.
curve-spline-empty-piece = Запитаний шматок сплайна лежить поза ним або не має довжини.
curve-spline-no-fit = Через ці точки не проходить єдиний сплайн. Розведіть точки, що лежать одна на одній.

# Points joined where they fall together.
curve-weld-bad-cell = Відстань { $cell }, на якій точки зливаються, не є розміром більшим за нуль. Повідомте про проблему.
curve-weld-not-finite = Точка містить число, що не є скінченним.
curve-weld-out-of-range = Точка лежить далі ніж { $limit } від початку координат. Перенесіть її ближче до початку координат.

# An offset of a curve that cannot be laid.
offset-past-radius = Еквідистанта доходить до радіуса { $radius }: з цього боку від кривої нічого не залишається. Задайте відстань, меншу за радіус.
offset-collapses-to-nothing = Від еквідистанти нічого не залишається: відстань більша, ніж дозволяє крива. Зменште відстань.
offset-not-finite = Крива або відстань не є скінченним числом. Введіть відстань заново.

# A text that cannot be outlined.
text-font-unreadable = Шрифт не прочитано: файл не є шрифтом або не містить цього накреслення. Виберіть інший шрифт.
text-missing-glyph = Шрифт не має знака для «{ $character }». Виберіть інший шрифт або приберіть цей знак.

## qymcad-mesh - refusals of meshes, subdivision cages, cylinders on a mesh and of filling an outline with triangles

# A mesh that cannot be taken.
mesh-too-many-vertices = Сітка має більше вершин, ніж тримає програма ({ $count }).
mesh-too-many-triangles = Сітка має більше трикутників, ніж тримає програма ({ $count }).
mesh-vertex-not-finite = Вершина { $vertex } сітки містить число, що не є скінченним. Сітку пошкоджено.
mesh-vertex-too-far = Вершина { $vertex } сітки лежить надто далеко від початку координат. Сітку пошкоджено або переміщено надто далеко.
mesh-corner-out-of-range = Трикутник { $triangle } сітки називає вершину { $corner }, а сітка має { $vertices ->
    [one] { $vertices } вершину
    [few] { $vertices } вершини
    [many] { $vertices } вершин
   *[other] { $vertices } вершини
}. Сітку пошкоджено.
mesh-normals-mismatched = Сітка має { $normals ->
    [one] { $normals } нормаль
    [few] { $normals } нормалі
    [many] { $normals } нормалей
   *[other] { $normals } нормалі
} на { $vertices ->
    [one] { $vertices } вершину
    [few] { $vertices } вершини
    [many] { $vertices } вершин
   *[other] { $vertices } вершини
}. Сітку пошкоджено.
mesh-triangle-out-of-range = Грань сітки називає трикутник { $triangle }, а сітка має { $triangles ->
    [one] { $triangles } трикутник
    [few] { $triangles } трикутники
    [many] { $triangles } трикутників
   *[other] { $triangles } трикутника
}. Сітку пошкоджено.
mesh-empty-face = Грань сітки не містить жодного трикутника. Сітку пошкоджено.
mesh-map-singular = Переміщення сплющує сітку або містить число, що не є скінченним. Перевірте масштаб і переміщення.

# A subdivision cage that cannot be taken.
mesh-cage-too-many-points = Поділений каркас має більше точок, ніж тримає програма ({ $count }). Поділіть його меншу кількість разів.
mesh-cage-point-not-finite = Точка { $point } каркаса містить число, що не є скінченним.
mesh-cage-too-few-corners = Грань { $face } каркаса має { $corners ->
    [one] { $corners } кут
    [few] { $corners } кути
    [many] { $corners } кутів
   *[other] { $corners } кута
}, а грані потрібно щонайменше три.
mesh-cage-corner-out-of-range = Грань { $face } каркаса називає точку { $corner }, а каркас має { $points ->
    [one] { $points } точку
    [few] { $points } точки
    [many] { $points } точок
   *[other] { $points } точки
}.

# A cylinder found on the triangles of a mesh.
mesh-cylinder-triangle-out-of-range = Грань називає трикутник { $triangle }, а сітка має { $triangles ->
    [one] { $triangles } трикутник
    [few] { $triangles } трикутники
    [many] { $triangles } трикутників
   *[other] { $triangles } трикутника
}.
mesh-cylinder-too-few-triangles = На циліндрі { $found ->
    [one] лежить лише { $found } трикутник
    [few] лежать лише { $found } трикутники
    [many] лежать лише { $found } трикутників
   *[other] лежать лише { $found } трикутника
}, а потрібно щонайменше три. Виберіть більшу круглу область.
mesh-cylinder-on-the-axis = Трикутники лежать на самій осі, або кромка не має радіуса. Виберіть круглу область сітки.
mesh-cylinder-no-length = Трикутники лежать з обох боків від кромки порівну, і напрямок уздовж осі не визначити. Виберіть область з одного боку від кромки.

# An outline with holes filled with triangles; the outline or a hole is named first.
mesh-ring-outer = Зовнішній контур
mesh-ring-hole = Отвір { $number }
mesh-triangulate-too-few-points = { $ring }: { $points ->
    [one] { $points } окрема точка
    [few] { $points } окремі точки
    [many] { $points } окремих точок
   *[other] { $points } окремої точки
}, а потрібно щонайменше три.
mesh-triangulate-not-finite = { $ring }: точка містить число, що не є скінченним.
mesh-triangulate-no-area = { $ring }: точки лежать на одній прямій і не охоплюють площі.
mesh-triangulate-hole-outside = Отвір { $number } лежить не всередині зовнішнього контуру.
mesh-triangulate-hole-not-bridged = Отвір { $number } перетинає зовнішній контур або інший отвір.
mesh-triangulate-crossing = Зовнішній контур або отвір перетинає сам себе або інший.

## qymcad-meshfit - recognising the surfaces of a mesh

meshfit-stopped = Роботу із сіткою зупинено.
meshfit-nothing-left = Не залишилося поверхні для розпізнавання: усі трикутники сітки ({ $dropped }) не мають площі або повторюють один одного.
meshfit-free-form = Це вільна форма, а не деталь із поверхонь: рельєф, скан або різьблення. Вона розпалася б приблизно на { $regions } граней, і працювати з таким тілом неможливо. Ввезіть сітку в «Обробку» як є. Якщо це все ж деталь, збільште «Спростити» або «Допуск».

## qymcad-kernel-port - what the geometry kernel answers

# A fillet or chamfer refusal: every edge picked is a smooth joint of an earlier fillet.
kernel-all-edges-smooth = Усі вибрані ребра є гладкими стиками попередніх скруглень: скругляти й знімати фаску нічого. Виберіть гострі ребра.
# A revolve refusal: the axis does not lie in the plane of the profile.
kernel-axis-across-profile-plane = Вісь обертання не лежить у площині профілю. Виберіть вісь у площині ескізу.
# A fillet or chamfer refusal; $scope is kernel-scope-every-edge or kernel-scope-these-edges.
kernel-blend-not-built = За цього розміру не вдається скруглити ребра чи зняти фаску { $scope }: { $why }{ $named ->
        [0] { "" }
        [one] , біля одного ребра
       *[other] , біля ребер: { $named }
    }. { $builds }
# Part of kernel-blend-not-built: the largest share of the size asked that builds.
kernel-blend-builds-at = Будується при { $percent } % заданого розміру: зменште розмір або виберіть менше ребер.
# Part of kernel-blend-not-built: no smaller size was found that builds.
kernel-blend-builds-smaller = Зменште розмір або виберіть менше ребер.
kernel-blend-stage-unsaid = ядро не назвало причину
kernel-blend-stage-no-start = грані не вміщують заокруглення такого розміру
kernel-blend-stage-walk-stopped = заокруглення обірвалося вздовж ребра
kernel-blend-stage-twisted = поверхня заокруглення вийшла скрученою
kernel-blend-stage-corner = заокруглення не сходяться у вершині, де зустрічаються
kernel-blend-stage-not-sound = отримане тіло не цілісне
kernel-blend-stage-over-ceiling = отримане тіло тримає грані із зазором більшим, ніж дозволяє вихідне тіло
kernel-blend-stage-crossing = заокруглення сусідніх ребер перетинають одне одне
kernel-blend-stage-face-eaten = заокруглення сходяться на грані, яку з'їдають цілком, і не лишають цілісного тіла
# A fillet or chamfer fault: the result stands past the body it was made from.
kernel-blend-past-body = Тіло після скруглення вийшло на { $beyond } за межі вихідного тіла, такий результат непридатний. Спробуйте інший розмір або скругліть менше ребер за раз.
# A fillet or chamfer fault: an edge lies on the seam of a round face.
kernel-blend-seam-stuck = Ребро лежить на шві круглої грані, і скруглення чи фаска на ньому не будуються. Виберіть ребра меншими групами або змініть розмір.
# A fillet or chamfer fault: the result has an impossible volume, in mm^3.
kernel-blend-volume-wrong = Тіло після скруглення вийшло з неможливим об'ємом ({ $before } -> { $after } мм³). Спробуйте інший розмір або скругліть менше ребер за раз.
# A fillet or chamfer refusal: the body has no edges at all.
kernel-body-has-no-edges = Тіло не має ребер для скруглення чи фаски.
# An operation fault: a body it reads is not built; $input is one of kernel-input-*.
kernel-body-not-held = Не побудовано тіло, потрібне цій операції: { $input }. Виправте операцію, яка його будує.
# An operation fault: the result is not a sound solid.
kernel-broken-solid = Результат не є цілісним тілом, і виправити його не вдалося. Спробуйте інший розмір або поставте операцію раніше за сусідні скруглення й фаски.
# A chamfer refusal: the leg is larger than a face beside the edge.
kernel-chamfer-too-big = { $named ->
        [0] Катет фаски { $leg } більший за грань поруч із ребром
        [one] Катет фаски { $leg } більший за грань поруч з одним ребром
       *[other] Катет фаски { $leg } більший за грань поруч із ребрами: { $named }
    }: { $takes }.
kernel-chamfer-takes-up-to = найбільший катет, за якого фаска будується, — { $leg }. Зменште катет
kernel-chamfer-takes-smaller = зменште катет
# A draft refusal: one face cannot be tilted from this neutral plane.
kernel-draft-face-cannot-tilt = Одну з граней не можна нахилити на { $angle }° від цієї нейтральної площини. Візьміть менший кут або іншу нейтральну грань.
# A draft refusal: the faces cannot be tilted at this angle.
kernel-draft-failed = Грані не нахиляються на { $angle }°. Найчастіше заважає тонка стінка: поставте ухил раніше за оболонку або візьміть менший кут.
# A refusal: none of the edges picked is on the body; $held is how many named edges the body has.
kernel-edges-not-found = { $asked ->
        [1] Вибраного ребра більше немає на тілі
        [one] Жодного з { $asked } вибраного ребра більше немає на тілі
        [few] Жодного з { $asked } вибраних ребер більше немає на тілі
        [many] Жодного з { $asked } вибраних ребер більше немає на тілі
       *[other] Жодного з { $asked } вибраних ребер більше немає на тілі
    }: операція вище на стрічці змінила тіло. { $held ->
        [0] Виправте цю операцію, потім виберіть ребра наново.
       *[other] Виберіть ребра наново.
    }
# An operation refusal: it produced nothing.
kernel-empty-result = Операція нічого не побудувала. Перевірте її значення й тіла, до яких вона застосовується.
# Відмова заокруглення: кути не стають на такому відступі від вершин.
kernel-corner-setback-not-built = Кути не стають на відступі { $setback }: ближче за найбільший радіус або катет біля кута або далі за ребро біля кута вони не вміщуються. Задайте відступ більший за найбільший радіус або катет і коротший за ребра або зніміть «Відступ на кутах», або виберіть кут стику «Плаский».
# A chamfer refusal: the reference face borders none of the edges.
kernel-chamfer-reference-apart = Опорна грань не прилягає до жодного ребра фаски. Виберіть грань біля ребра або зніміть опорну грань.
# A chamfer refusal: the angle runs the bevel past the other face of an edge.
kernel-chamfer-angle-open = За кута { $angle } фаска не доходить до другої грані ребра. Задайте кут менший за { $most }.
kernel-full-round-not-found = Повному заокругленню потрібна пласка грань між двома пласкими гранями, що йдуть уздовж неї в один бік, як верх ребра жорсткості: виберіть середню грань такого ребра.
# A fillet refusal: the faces of an edge rounded by a chord meet smoothly along it.
kernel-chord-faces-tangent = Грані ребра сходяться гладко на його протязі: заокруглення там не може бути завширшки з хорду. Заокругліть це ребро радіусом або вилучіть його.
kernel-chord-tilt-past-faces = Хорду нахилено далі, ніж лишають місця грані ребра: один її катет ліг би ні на що. Зменште нахил.
# A fillet refusal: two radii given along one chain of tangent edges.
kernel-fillet-radii-along-one-chain = Ребрам, що плавно продовжують одне одного, задано різні радіуси: такий ланцюжок заокруглюється одним радіусом. Задайте його ребрам один радіус або заокругліть їх окремими операціями.
kernel-chamfer-sizes-along-one-chain = Ребрам, що плавно продовжують одне одне, задано різні розміри фаски: такий ланцюжок знімається одним розміром. Задайте його ребрам один розмір або зніміть фаски окремими операціями.
# A chamfer refusal: its bevels mitred at a corner were not built there.
kernel-chamfer-mitre-not-built = Кут стику «На вус» будується там, де ребра фаски, що сходяться в кут, прямі або дуги навколо осі своїх граней і йдуть усі в один бік або два в один, а одне пряме в інший, і скіс закінчується на пласкій грані. Виберіть інший кут стику або зробіть фаски цих ребер окремо.
# Відмова: результат став придатним лише після ремонту, що лишив зазори, більші за допустимі.
kernel-tolerance-over-ceiling = Результат тримається лише із зазорами до { $tolerance } мкм, а допустимо не більше { $ceiling } мкм. Змініть розмір або побудуйте інакше.
kernel-body-too-loose = Ребра тіла розходяться до { $tolerance } мкм, а операція читає не більше { $ceiling } мкм. Полагодьте тіло або імпортуйте його знову з меншим допуском.
# An extrude refusal: the face it should reach up to is behind its start.
kernel-face-not-ahead = Грань, до якої має йти видавлювання, не лежить попереду профілю. Виберіть грань у напрямку видавлювання або розверніть напрямок.
# A refusal: none of the faces picked is on the body; $held is how many named faces the body has.
kernel-faces-not-found = { $asked ->
        [1] Вибраної грані більше немає на тілі
        [one] Жодної з { $asked } вибраної грані більше немає на тілі
        [few] Жодної з { $asked } вибраних граней більше немає на тілі
        [many] Жодної з { $asked } вибраних граней більше немає на тілі
       *[other] Жодної з { $asked } вибраних граней більше немає на тілі
    }: операція вище на стрічці змінила тіло. { $held ->
        [0] Виправте цю операцію, потім виберіть грані наново.
       *[other] Виберіть грані наново.
    }
# An operation fault inside the geometry library.
kernel-fault = Геометрія не побудувалася через внутрішню помилку. Збережіть проєкт і повідомте про проблему.
# A refusal of every door: the geometry kernel did not start on this machine.
# An import refusal: the file is not there.
kernel-file-missing = Файл не знайдено: { $path }. Перевірте, що він досі є в цій теці.
# An import refusal; $format is kernel-format-step or kernel-format-iges.
kernel-file-not-readable = Файл не читається як { $format }. Перевірте, що файл цілий і справді в цьому форматі.
# An import refusal: the file was read and holds no shape.
kernel-file-nothing-inside = У файлі { $format } немає геометрії для імпорту.
# A fillet refusal: each edge takes the radius alone, not together.
kernel-fillet-edges-one-by-one = Скруглення { $radius } береться на цих ребрах лише по одному: сусідні скруглення перетинаються. Зменште радіус або скругліть ребра окремими операціями.
# A fillet refusal; $takes is kernel-fillet-takes-up-to, -nothing or -no-radius, $smooth the smooth joints passed over.
kernel-fillet-radius-too-big = { $edges ->
        [one] Скруглення { $radius } не береться на { $edges } ребрі
        [few] Скруглення { $radius } не береться на { $edges } ребрах
        [many] Скруглення { $radius } не береться на { $edges } ребрах
       *[other] Скруглення { $radius } не береться на { $edges } ребрах
    }: { $takes }.{ $smooth ->
        [0] { "" }
        [one] { " " }Пропущено { $smooth } гладкий стик попереднього скруглення.
        [few] { " " }Пропущено { $smooth } гладкі стики попередніх скруглень.
        [many] { " " }Пропущено { $smooth } гладких стиків попередніх скруглень.
       *[other] { " " }Пропущено гладких стиків попередніх скруглень: { $smooth }.
    }
# Part of kernel-fillet-radius-too-big: the edges take no radius at all.
kernel-fillet-takes-nothing = вони не беруть жодного радіуса: їхні кінці впираються в гладкий стик попереднього скруглення. Приберіть ці ребра з вибору або спочатку скругліть сусідні
kernel-fillet-takes-no-radius = ядро не будує в них жодного радіуса, навіть значно меншого за заданий. Приберіть ці ребра з вибору або скругліть їх окремим скругленням
# Part of kernel-fillet-radius-too-big: the largest radius the edges take.
kernel-fillet-takes-up-to = найбільший радіус, який вони беруть, { $radius }. Зменште радіус
# The name of a file format, in kernel-file-* and kernel-write-failed.
kernel-format-iges = IGES
# The name of a file format, in kernel-file-* and kernel-write-failed.
kernel-format-step = STEP
# A helical feature refusal; $stage is one of kernel-helix-stage-*.
kernel-helix-not-built = Гвинтовий елемент не побудувався: { $stage }. Змініть крок, глибину або профіль.
# A helical feature refusal: the profile reaches past the axis.
kernel-helix-profile-past-axis = Профіль заходить за вісь: він глибший за радіус, у який урізається. Зробіть глибину меншою за радіус.
# Part of kernel-helix-not-built: the step that did not come out.
kernel-helix-stage-cap = торцева грань не замкнулася
# Part of kernel-helix-not-built: the step that did not come out.
kernel-helix-stage-face = дві сусідні напрямні не утворили грань
# Part of kernel-helix-not-built: the step that did not come out.
kernel-helix-stage-pipe = профіль не вдалося провести вздовж гвинтової лінії
# Part of kernel-helix-not-built: the step that did not come out.
kernel-helix-stage-profile = профіль не залишився замкненим контуром на початку гвинтової лінії
# Part of kernel-helix-not-built: the step that did not come out.
kernel-helix-stage-rail = не побудувалася напрямна гвинтової поверхні
# Part of kernel-helix-not-built: the step that did not come out.
kernel-helix-stage-sew = грані не зшилися в замкнене тіло
# A helical feature refusal: the helix is too short to build.
kernel-helix-too-short = Гвинтова лінія закоротка для побудови. Збільште довжину.
# Part of kernel-body-not-held: which body is missing.
kernel-input-asked = тіло, про яке поставлено запитання
# Part of kernel-body-not-held: which body is missing.
kernel-input-join = тіло, до якого приєднується пластина
# Part of kernel-body-not-held: which body is missing.
kernel-input-path-body = тіло з ребрами траєкторії
# Part of kernel-body-not-held: which body is missing.
kernel-input-sheet = лист для зшивання
# Part of kernel-body-not-held: which body is missing.
kernel-input-source = тіло, до якого вона застосовується
# Part of kernel-body-not-held: which body is missing.
kernel-input-surface = поверхня, що замінює грані
# Part of kernel-body-not-held: which body is missing.
kernel-input-tool = тіло-інструмент
# A loft refusal: fewer than two sections are given.
kernel-loft-needs-two-sections = { $given ->
    [0] Лофту потрібно щонайменше два перерізи, а не вибрано жодного. Виберіть ескізи-перерізи по черзі.
    [1] Лофту потрібно щонайменше два перерізи, а вибрано лише один. Виберіть ще один ескіз-переріз.
   *[other] Лофту потрібно щонайменше два перерізи, вибрано перерізів: { $given }. Виберіть ескізи-перерізи наново.
}
# A loft refusal: no surface runs through the sections.
kernel-loft-not-built = Через ці перерізи не вдалося провести поверхню. Перевірте, що перерізи замкнені, ідуть по черзі й не перекручені одне відносно одного.
# A mesh recognition refusal; $stage is one of kernel-recognise-stage-*.
kernel-mesh-not-recognised = Сітку не вдалося розпізнати в точні поверхні: { $stage }. Імпортуйте її як є, тілом із пласких граней.
# A mesh that is no part; $faces is a count.
kernel-mesh-free-form = Це вільна форма, а не деталь із поверхонь: рельєф, скан або різьблення. Вона розпалася б приблизно на { $faces } граней, і працювати з таким тілом неможливо. Ввезіть сітку в «Обробку» як є. Якщо це все ж деталь, збільште «Спростити» або «Допуск».
# A mesh refusal: the triangles do not sew into a closed body.
kernel-mesh-not-sewn = Сітку не вдалося зшити в замкнене тіло: найчастіше в ній є діри або незв'язані трикутники. Виправте сітку або імпортуйте її як сітку.
# A mirror refusal: a hollow body mirrored about its own face and kept with its image.
kernel-mirror-of-hollow-body = Порожнисте тіло, віддзеркалене за власною гранню й залишене разом із відображенням, дає зайві стінки всередині. Віддзеркальте тіло до оболонки або виберіть іншу площину.
# Part of kernel-nothing-named: what was to be selected.
kernel-named-boundary-edges = ребра межі
# Part of kernel-nothing-named: what was to be selected.
kernel-named-copies = положення копій
# Part of kernel-nothing-named: what was to be selected.
kernel-named-edges = ребра
# Part of kernel-nothing-named: what was to be selected.
kernel-named-faces = грані
# Part of kernel-nothing-named: what was to be selected.
kernel-named-path-edges = ребра траєкторії
# Part of kernel-nothing-named: what was to be selected.
kernel-named-sheets = листи для зшивання
# Part of kernel-nothing-named: what was to be selected.
kernel-named-sites = місця отворів
# An operation refusal: it needs a solid and the body is a surface.
kernel-needs-solid = Ця операція працює з тілом, а тут поверхня. Спочатку надайте поверхні товщину.
# An operation refusal: it works on a body and there is none.
kernel-needs-source-body = Операція застосовується до тіла, а тіла ще немає. Спочатку створіть тіло.
# A profile operation refusal: there is no profile.
kernel-no-profile = Немає профілю, з якого будувати. Виберіть замкнений контур ескізу.
# An operation refusal: a size is zero or below; $size is one of kernel-size-*.
kernel-not-above-zero = Значення має бути більшим за нуль: { $size }.
# A display fault: the body could not be turned into triangles for the view.
kernel-not-tessellated = Тіло не вдалося підготувати до показу. Збережіть проєкт і повідомте про проблему.
# A warning on a built fillet or chamfer: some edges were left out.
kernel-note-edges-dropped = { $dropped ->
    [one] { $dropped } з { $asked } ребер не взялося й залишилося гострим, решту зроблено. Відкрийте операцію подвійним клацанням, щоб вибрати інші ребра або інший розмір.
    [few] { $dropped } з { $asked } ребер не взялися й залишилися гострими, решту зроблено. Відкрийте операцію подвійним клацанням, щоб вибрати інші ребра або інший розмір.
    [many] { $dropped } з { $asked } ребер не взялися й залишилися гострими, решту зроблено. Відкрийте операцію подвійним клацанням, щоб вибрати інші ребра або інший розмір.
   *[other] { $dropped } з { $asked } ребер не взялися й залишилися гострими, решту зроблено. Відкрийте операцію подвійним клацанням, щоб вибрати інші ребра або інший розмір.
}
# A warning on an imported body; $why is the refusal that kept it from being cleaned.
kernel-note-kept-as-it-came = Імпортоване тіло не вдалося впорядкувати, його залишено таким, яким воно прийшло з файлу. { $why }
# A warning on a built body: it was built a hair short of the size asked; $by is the share.
kernel-note-stepped-back = Розмір точно не будується, тому тіло побудовано трохи меншим (на одну частину з { $parts }). Перевірте результат.
# A warning on a built body: a rounding ran out to nothing at an end; $percent is the share of the end edge.
kernel-note-ran-out = Заокруглення не могло закінчитися на своєму радіусі й сходить нанівець на відрізку до { $percent } % кінцевого ребра. Перевірте результат.
kernel-note-inner-rounding-sharp = Стінка тонша за заокруглення, яке вона вбирає, і { $edges } { $edges ->
    [one] внутрішнє ребро лишилося гострим
    [few] внутрішні ребра лишилися гострими
   *[many] внутрішніх ребер лишилися гострими
}: їхнє заокруглення залишком радіуса не побудувалося. Зробіть стінку товщою за заокруглення або заокругліть ці ребра самі.
kernel-note-kept-on-surface = Заокруглення вздовж ребер не змогло замкнути { $contours ->
    [one] { $contours } кінець
    [few] { $contours } кінці
   *[many] { $contours } кінців
} на гранях там, і { $contours ->
    [one] цей контур побудовано
   *[other] ці контури побудовано
} по поверхні граней за їхніми ребрами. Перевірте кінець заокруглення; відкрийте його знову й застосуйте, щоб заокруглення вибрало саме, або позначте «Зберігати поверхню».
# An operation refusal: it was to add material and added none; volumes in mm^3.
kernel-nothing-added = Операція не додала матеріалу ({ $before } -> { $after } мм³). Перевірте значення операції та її положення відносно тіла.
# An intersection refusal: the bodies share no volume.
kernel-nothing-in-common = Тіла не мають спільного об'єму: вони стоять окремо або лише торкаються. Виберіть інше тіло або інший вид операції.
# A pattern of features refusal: what a feature changed of its body is not found.
kernel-feature-change-not-found = Не знайдено, що елемент змінив на цьому тілі, тому його не можна повторити. Зробіть масив усього тіла.
# An operation refusal: nothing was selected for it; $what is one of kernel-named-*.
kernel-nothing-named = Для операції нічого не вибрано: { $what }. Виберіть їх і застосуйте знову.
# An operation refusal: it was to remove material and removed none; volumes in mm^3.
kernel-nothing-removed = Операція не зняла матеріалу ({ $before } -> { $after } мм³): інструмент не заходить у тіло. Перевірте, де розташований інструмент і на яку глибину він іде.
# An export refusal: the tree to write is empty.
kernel-nothing-to-write = Записувати нічого: в експорті немає жодного тіла. Виберіть тіла для експорту й повторіть.
# A face offset refusal: a round face moved to or past its axis.
kernel-offset-past-radius = Кругла грань, зміщена до своєї осі на радіус ({ $radius }) або більше, сходиться на осі й вивертається. Задайте відстань меншу за { $radius } або зміщуйте в інший бік.
# The name of the operation a refusal was given for.
kernel-op-ask = Вимірювання моделі
# The name of the operation a refusal was given for.
kernel-op-boolean = Булева операція з тілами
# The name of the operation a refusal was given for.
kernel-op-chamfer = Зняття фаски
# The name of the operation a refusal was given for.
kernel-op-copy-faces = Копіювання граней
# The name of the operation a refusal was given for.
kernel-op-draft = Ухил граней
# The name of the operation a refusal was given for.
kernel-op-fillet = Скруглення ребер
# The name of the operation a refusal was given for.
kernel-op-from-mesh = Побудова тіла з сітки
# The name of the operation a refusal was given for.
kernel-op-helical = Побудова гвинтового елемента
# The name of the operation a refusal was given for.
kernel-op-hole = Свердління отворів
# The name of the operation a refusal was given for.
kernel-op-land-import = Розміщення імпортованого тіла
# The name of the operation a refusal was given for.
kernel-op-load-bodies = Завантаження геометрії
# The name of the operation a refusal was given for.
kernel-op-loft = Побудова лофта
# The name of the operation a refusal was given for.
kernel-op-mirror = Дзеркальне відображення тіла
# The name of the operation a refusal was given for.
kernel-op-move = Переміщення тіла
# The name of the operation a refusal was given for.
kernel-op-offset-faces = Зміщення граней
# The name of the operation a refusal was given for.
kernel-op-patch = Побудова латки
# The name of the operation a refusal was given for.
kernel-op-pattern = Побудова масиву
# The name of the operation a refusal was given for.
kernel-op-feature-pattern = Побудова масиву елементів
# The name of the operation a refusal was given for.
kernel-op-primitive = Побудова примітива
# The name of the operation a refusal was given for.
kernel-op-prism = Видавлювання
# The name of the operation a refusal was given for.
kernel-op-push-face = Переміщення грані
# The name of the operation a refusal was given for.
kernel-op-recognise = Розпізнавання сітки
# The name of the operation a refusal was given for.
kernel-op-remove-faces = Видалення граней
# The name of the operation a refusal was given for.
kernel-op-replace-faces = Заміна граней
# The name of the operation a refusal was given for.
kernel-op-revolve = Обертання
# The name of the operation a refusal was given for.
kernel-op-save-bodies = Збереження геометрії
# The name of the operation a refusal was given for.
kernel-op-shell = Побудова оболонки
# The name of the operation a refusal was given for.
kernel-op-split-body = Розділення тіла
# The name of the operation a refusal was given for.
kernel-op-split-faces = Розділення граней
# The name of the operation a refusal was given for.
kernel-op-stitch = Зшивання листів
# The name of the operation a refusal was given for.
kernel-op-sweep = Протягування
# The name of the operation a refusal was given for.
kernel-op-take-solid = Виділення одного тіла з кількох
# The name of the operation a refusal was given for.
kernel-op-tessellate = Підготовка до показу
# The name of the operation a refusal was given for.
kernel-op-thicken = Потовщення
# The name of the operation a refusal was given for.
kernel-op-trim = Обрізання
# A patch refusal: too few boundary edges are on the body to close the boundary.
kernel-patch-boundary-open = { $found ->
    [0] Жодне з { $asked } ребер межі не лежить на тілі, а незамкнена межа не обмежує латку. Виберіть ребра замкненої межі наново.
    [one] Лише { $found } з { $asked } ребер межі лежить на тілі, а незамкнена межа не обмежує латку. Виберіть ребра замкненої межі наново.
    [few] Лише { $found } з { $asked } ребер межі лежать на тілі, а незамкнена межа не обмежує латку. Виберіть ребра замкненої межі наново.
    [many] Лише { $found } з { $asked } ребер межі лежать на тілі, а незамкнена межа не обмежує латку. Виберіть ребра замкненої межі наново.
   *[other] Лише { $found } з { $asked } ребер межі лежать на тілі, а незамкнена межа не обмежує латку. Виберіть ребра замкненої межі наново.
}
# A patch refusal: no face spans these edges.
kernel-patch-not-built = На ці ребра не натягується поверхня. Виберіть ребра, що утворюють одну замкнену межу.
# A sweep refusal; $fault is one of kernel-path-not-joined, kernel-path-no-start-direction, kernel-path-too-short.
kernel-path-broken = Траєкторія протягування непридатна: { $fault }. Вкажіть траєкторію наново.
# A sweep refusal: the edges of the path do not join into one chain.
kernel-path-edges-apart = Ребра траєкторії не сходяться кінець у кінець в один ланцюг. Виберіть ребра, що йдуть одне за одним.
# A sweep refusal: edges of the path are no longer on the body.
kernel-path-edges-lost = { $lost ->
    [one] { $lost } ребро траєкторії більше не лежить на тілі: тіло перебудувалося без нього. Вкажіть ребра траєкторії наново.
    [few] { $lost } ребра траєкторії більше не лежать на тілі: тіло перебудувалося без них. Вкажіть ребра траєкторії наново.
    [many] { $lost } ребер траєкторії більше не лежать на тілі: тіло перебудувалося без них. Вкажіть ребра траєкторії наново.
   *[other] { $lost } ребер траєкторії більше не лежать на тілі: тіло перебудувалося без них. Вкажіть ребра траєкторії наново.
}
# Part of kernel-path-broken: the first piece of the path has zero length.
kernel-path-no-start-direction = її перша ділянка нульової довжини, і вона не має напрямку на початку
# Part of kernel-path-broken: the curves of the path do not join.
kernel-path-not-joined = її криві не сходяться кінець у кінець в один ланцюг
# Part of kernel-path-broken: the path is too short.
kernel-path-too-short = вона закоротка
# A split refusal: the plane crosses no face of the body.
kernel-plane-crosses-no-face = Площина не перетинає жодної грані тіла. Перемістіть площину так, щоб вона різала тіло.
# A thicken refusal: the plate did not join the body.
kernel-plate-not-joined = Пластина не з'єдналася з тілом. Перевірте, що грань торкається тіла й товщина йде в потрібний бік.
# A revolve refusal: the profile crosses the axis.
kernel-profile-crosses-axis = Профіль перетинає вісь обертання. Відсуньте профіль від осі або накресліть половину перерізу, що прилягає до осі.
# A profile operation refusal: the profile does not close into a face.
kernel-profile-not-closed = Профіль не замикається в грань. Замкніть контур в ескізі.
# A push of a face refusal: a curved face moves only between flat neighbours.
kernel-push-curved-face = Крива грань зсувається лише між пласкими сусідами. Виберіть пласку грань або криву грань між пласкими.
# A push of a face refusal; $stage is one of kernel-push-stage-*.
kernel-push-not-built = Грань не зсунулася: { $stage }. Візьміть меншу відстань.
# Part of kernel-push-not-built: the step that did not come out.
kernel-push-stage-offset = зміщення кривої грані не замкнулося в тіло
# Part of kernel-push-not-built: the step that did not come out.
kernel-push-stage-result = після зсуву грані тіло виявилося порожнім
# Part of kernel-push-not-built: the step that did not come out.
kernel-push-stage-tool = з грані не вдалося побудувати тіло, яке її зсуває
# A hole refusal: the counterbore or countersink is not wider than the hole.
kernel-recess-not-wider = Цекування чи зенкування { $recess } не ширше за отвір { $hole }, і уступу немає. Зробіть його ширшим за отвір.
# Part of kernel-mesh-not-recognised: the step that did not come out.
kernel-recognise-stage-faces = за знайденими контурами не побудовано жодної грані
# Part of kernel-mesh-not-recognised: the step that did not come out.
kernel-recognise-stage-regions = сітка не розділилася на поверхні
# Part of kernel-mesh-not-recognised: the step that did not come out.
kernel-recognise-stage-sew = грані не зшилися в тіло
# A removal of faces refusal: the body could not be closed after it.
kernel-remove-faces-not-closed = Після видалення граней тіло не закрилося: сусідні грані не продовжуються до зустрічі. Видаляйте елемент цілком (отвір разом із дном, бобишку разом із верхом) або менше граней.
# A removal of faces refusal: the body has as many faces as before.
kernel-removed-no-face = Жодну грань не видалено: тіло повернулося з тією ж кількістю граней. Виберіть грані наново.
# Part of kernel-blend-not-built: which edges.
kernel-scope-every-edge = на всіх ребрах тіла
# Part of kernel-blend-not-built: which edges.
kernel-scope-these-edges = на вибраних ребрах
# A loft refusal: one section does not close; $section counts from 1.
kernel-section-not-closed = Переріз { $section } з { $of } не замикається в контур. Замкніть контур у його ескізі.
# A fault: the saved geometry of a body cannot be read.
kernel-shape-bytes-unreadable = Збережену геометрію тіла не вдається прочитати. Перебудуйте модель; якщо це повториться, збережіть проєкт і повідомте про проблему.
# A shell refusal; $stage is one of kernel-shell-stage-*.
kernel-shell-not-built = Оболонка не побудувалася: { $stage }{ $cause }. Спробуйте іншу товщину стінки або зробіть оболонку раніше на стрічці, поки тіло простіше.
# A shell refusal: the body is made of several closed shells.
kernel-shell-of-multi-shell-body = { $shells ->
    [one] Тіло з { $shells } оболонки не можна перетворити на оболонку цілком: воно вже порожнисте або зібране з копій. Зробіть оболонку раніше, до масиву, дзеркала або другої оболонки.
    [few] Тіло з { $shells } оболонок не можна перетворити на оболонку цілком: воно вже порожнисте або зібране з копій. Зробіть оболонку раніше, до масиву, дзеркала або другої оболонки.
    [many] Тіло з { $shells } оболонок не можна перетворити на оболонку цілком: воно вже порожнисте або зібране з копій. Зробіть оболонку раніше, до масиву, дзеркала або другої оболонки.
   *[other] Тіло з { $shells } оболонок не можна перетворити на оболонку цілком: воно вже порожнисте або зібране з копій. Зробіть оболонку раніше, до масиву, дзеркала або другої оболонки.
}
# Part of kernel-shell-not-built: the step that did not come out.
kernel-shell-stage-halves = дві половини стінки по центру не з'єдналися
# Part of kernel-shell-not-built: the step that did not come out.
kernel-shell-stage-offset = грані не зміщуються в стінку
# Part of kernel-shell-not-built: the step that did not come out.
kernel-shell-stage-opening = грань, що відкривається, не вдалося прорізати крізь стінку
# Part of kernel-shell-not-built: the step that did not come out.
kernel-shell-stage-wall = стінку не вдалося вирізати з тіла
# Part of kernel-shell-not-built: why the kernel could not offset the faces, after the step.
kernel-offset-cause-unsaid = ; ядро не назвало причину
# Part of kernel-shell-not-built: why the kernel could not offset the faces, after the step.
kernel-offset-cause-bad-normals = ; у грані в якійсь точці немає напрямку назовні: її поверхня там складається або звужується в точку
# Part of kernel-shell-not-built: why the kernel could not offset the faces, after the step.
kernel-offset-cause-c0 = ; у грані всередині злам
# Part of kernel-shell-not-built: why the kernel could not offset the faces, after the step.
kernel-offset-cause-not-connected = ; те, що лишилося після розкриттів, не тримається разом
# Part of kernel-shell-not-built: why the kernel could not offset the faces, after the step.
kernel-offset-cause-trim-edges = ; зміщені грані не вдалося обрізати там, де вони зустрічаються
# Part of kernel-shell-not-built: why the kernel could not offset the faces, after the step.
kernel-offset-cause-fuse-vertices = ; кути зміщених граней не вдалося звести
# Part of kernel-shell-not-built: why the kernel could not offset the faces, after the step.
kernel-offset-cause-extend-edge = ; зміщену грань не вдалося продовжити до сусідньої
# Part of kernel-shell-not-built: why the kernel could not offset the faces, after the step.
kernel-offset-cause-mixed = ; уздовж одного ребра дві грані сходяться місцями гладко, місцями під кутом
# Part of kernel-shell-not-built: why the kernel could not offset the faces, after the step.
kernel-offset-cause-degenerated-face = ; грань вивернулася б: стінка товща за її найтугіший вигин
# Part of kernel-shell-not-built: why the kernel could not offset the faces, after the step.
kernel-offset-cause-no-faces = ; у стінки не вийшло жодної грані
# A shell refusal: the wall is at least as thick as the smallest rounding of the body.
kernel-shell-thickness-over-round = Стінка { $thickness } не тонша за найдрібніше скруглення тіла ({ $round }): зміщення з'їдає його повністю, і оболонка не будується. Візьміть стінку тоншу за { $round } або збільште скруглення.
# Part of kernel-not-above-zero: which size.
kernel-size-angle = кут
# Part of kernel-not-above-zero: which size.
kernel-size-depth = глибина
# Part of kernel-not-above-zero: which size.
kernel-size-diameter = діаметр
# Part of kernel-not-above-zero: which size.
kernel-size-distance = відстань
# Part of kernel-not-above-zero: which size.
kernel-size-height = висота
# Part of kernel-not-above-zero: which size.
kernel-size-lead = хід гвинтової лінії
# Part of kernel-not-above-zero: which size.
kernel-size-leg = катет фаски
# Part of kernel-not-above-zero: which size.
kernel-size-length = довжина
# Part of kernel-not-above-zero: which size.
kernel-size-radius = радіус
# Part of kernel-not-above-zero: which size.
kernel-size-starts = кількість заходів
# Part of kernel-not-above-zero: which size.
kernel-size-chord = хорда
# Part of kernel-not-above-zero: which size.
kernel-size-surface-radius = радіус поверхні, по якій іде гвинтова лінія
# Part of kernel-not-above-zero: which size.
kernel-size-thickness = товщина
# A refusal: the body has no solid at the place asked; $solid counts from 1.
kernel-solid-missing = { $solids ->
    [one] Тіло не має частини номер { $solid }: у ньому { $solids } частина. Виберіть наявну частину.
    [few] Тіло не має частини номер { $solid }: у ньому { $solids } частини. Виберіть наявну частину.
    [many] Тіло не має частини номер { $solid }: у ньому { $solids } частин. Виберіть наявну частину.
   *[other] Тіло не має частини номер { $solid }: у ньому { $solids } частин. Виберіть наявну частину.
}
# A fault: an operation that makes a body from nothing was given a body.
kernel-source-unused = Операції передано тіло, яке вона не використовує. Збережіть проєкт і повідомте про проблему.
# A split refusal: the body fell into another number of pieces than asked.
kernel-split-piece-count = { $got ->
    [one] Тіло ділиться на { $got } частину замість { $asked }. Перемістіть площину або задайте кількість частин наново.
    [few] Тіло ділиться на { $got } частини замість { $asked }. Перемістіть площину або задайте кількість частин наново.
    [many] Тіло ділиться на { $got } частин замість { $asked }. Перемістіть площину або задайте кількість частин наново.
   *[other] Тіло ділиться на { $got } частин замість { $asked }. Перемістіть площину або задайте кількість частин наново.
}
# A stitch refusal: the sheets do not touch.
kernel-stitch-nothing-joined = Нічого не зшито: вибрані листи не мають спільних кромок і не торкаються. Виберіть листи, що стикуються кромка до кромки.
# Said when the person stopped the work.
kernel-stopped = Операцію зупинено.
# A replacement of faces refusal: the sheet does not close the opening.
kernel-surface-does-not-close = { $free ->
    [one] Поверхня не закриває проріз: { $free } кромка залишилася без пари. Будуйте латку за тими ж кромками, що обводять замінювані грані.
    [few] Поверхня не закриває проріз: { $free } кромки залишилися без пари. Будуйте латку за тими ж кромками, що обводять замінювані грані.
    [many] Поверхня не закриває проріз: { $free } кромок залишилися без пари. Будуйте латку за тими ж кромками, що обводять замінювані грані.
   *[other] Поверхня не закриває проріз: { $free } кромок залишилися без пари. Будуйте латку за тими ж кромками, що обводять замінювані грані.
}
# A sweep refusal: the profile could not be carried along the path.
kernel-sweep-not-built = Профіль не вдалося провести вздовж траєкторії. Перевірте, що профіль стоїть на початку траєкторії поперек неї.
# A sweep refusal: the profile stopped being a face when carried to the start of the path.
kernel-sweep-profile-lost = Під час перенесення до початку траєкторії профіль перестав бути гранню. Поставте профіль на початок траєкторії.
# A thicken refusal: the face cannot be made a plate of this thickness.
kernel-thicken-not-built = З грані не виходить пластина такої товщини. Візьміть меншу товщину.
# A helical feature refusal: more starts than can be built.
kernel-too-many-starts = { $starts ->
    [one] Задано { $starts } захід, а будується не більше { $limit }. Зменште кількість заходів.
    [few] Задано { $starts } заходи, а будується не більше { $limit }. Зменште кількість заходів.
    [many] Задано { $starts } заходів, а будується не більше { $limit }. Зменште кількість заходів.
   *[other] Задано { $starts } заходів, а будується не більше { $limit }. Зменште кількість заходів.
}
# A primitive refusal: the tube of a torus is not thinner than its ring.
kernel-torus-through-itself = Трубка не тонша за кільце, і такий тор перетинає сам себе. Зробіть радіус трубки меншим за радіус кільця.
# A trim refusal: the tool does not divide the body.
kernel-trim-divides-nothing = Інструмент не ділить тіло: відрізати нічого. Перемістіть інструмент так, щоб він прорізав тіло.
# A trim refusal: no piece lies on the side to keep.
kernel-trim-keeps-nothing = Там, де клацнули аркуш, немає жодної його частини. Відкрийте обрізку знову й клацніть ту частину аркуша, що має лишитися.
# A fault: the profile came in a layout of another version.
kernel-wire-version = Профіль надійшов у записі версії { $got }, яку ця програма не читає. Збережіть проєкт і повідомте про проблему.
# An export fault: a body to write is not built.
kernel-write-body-not-held = Тіло для експорту не побудовано. Перебудуйте модель і повторіть експорт.
# An export fault: the file could not be written.
kernel-write-failed = Файл { $format } не вдалося записати. Перевірте, що в теку можна записувати й на диску є місце.
contour-lost-letter = Літеру втрачено: її текст переведено в допоміжний або переписано. Виберіть іншу літеру.
contour-lost-not-drawn = Контур втрачено: його криву переведено в допоміжну. Поверніть криву в геометрію або виберіть інший контур.
contour-lost-opens = Контур не замкнений і не утворює області. Замкніть його в ескізі або виберіть інший.
contour-lost-waits = Контур втрачено: його криві або текст видалено в ескізі. Виберіть інший.
copy-insides-in-source = Це копія підзбірки: її склад змінюється в джерелі.
datum-here-never-placed = Датум жодного разу не був побудований: закріпити його ніде. Вкажіть його опору заново.
joint-in-a-copy = Це копія підзбірки: її з'єднання та спряження змінюються в джерелі.
op-datum-where-it-stands = Закріпити «{ $name }» на місці
rebuild-seat-aside = Те, на чому це стоїть, зараз не побудовано — за рисою відкату, вимкнено або з помилкою: воно стоїть там, де стояло, і повернеться на опору, коли та побудується.
timeline-reorder-out-of-history = Ескіз і допоміжна геометрія стоять поза порядком побудови: їх читають, де б вони не стояли. Щоб змінити, на чому вони стоять, вкажіть їм іншу площину або грань.

cam-nothing-to-import = Виберіть тіло деталі, щоб ввезти його в обробку.
cam-part-already-imported = Це тіло вже є в обробці.
cam-part-twice = Одне тіло вибрано двічі: виберіть кожне тіло один раз.
cam-no-such-part = Цієї деталі більше немає в обробці.
cam-copy-no-shape = Тіло не має точної форми: виберіть тверде тіло деталі.
cam-part-unchanged = Деталь така сама, якою її ввезли: ввозити знову нічого.
cam-section-unreadable = Дані обробки в цьому файлі не читаються. Їх збережено як є.
cam-section-unwritable = Дані обробки не вдалося записати.
cam-section-newer = Дані обробки записано новішою версією програми (версія { $found }; ця читає до { $reads }). Оновіть програму, щоб працювати з ними.
toolpath-not-finite = Одне зі значень завдання — не число. Введіть число.
toolpath-feed-not-positive = При подачі { $feed } мм/хв фреза не рухається. Введіть подачу, більшу за нуль.
toolpath-speed-not-positive = При { $speed } об/хв шпиндель не ріже. Введіть оберти, більші за нуль.
toolpath-diameter-not-positive = Фреза діаметром { $diameter } нічого не ріже. Введіть діаметр, більший за нуль.
toolpath-no-flutes = Фреза без зубів нічого не ріже. Введіть хоча б один зуб.
toolpath-flute-length-not-positive = Різальна частина завдовжки { $length } нічого не ріже. Введіть довжину, більшу за нуль.
toolpath-tool-number-zero = Інструмент номер 0 звільняє шпиндель. Введіть номер від 1.
toolpath-step-down-not-positive = Із кроком униз { $step } до дна не дійти. Введіть крок, більший за нуль.
toolpath-lead-out-of-range = Підвід { $size } не підходить. Введіть підвід, більший за нуль і не більший за { $most }.
toolpath-slope-out-of-range = Кут врізання { $slope }° не підходить. Введіть кут від { $least }° до { $most }°.
toolpath-helix-out-of-range = Радіус спіралі { $radius } не підходить. Введіть радіус від { $least } до { $most }.
toolpath-run-out-out-of-range = Вихід за край { $size } не підходить. Введіть нуль або більше, але не більше за { $most }.
toolpath-dwell-zero = Пауза без часу нічого не робить. Введіть час, більший за нуль.
toolpath-clearance-below-retract = Безпечна висота { $clearance } нижча за висоту відведення { $retract }. Підніміть безпечну висоту.
toolpath-retract-not-above-top = Висота відведення { $retract } не вища за верх { $top }. Підніміть висоту відведення.
toolpath-feed-above-retract = Висота подачі { $feed } вища за висоту відведення { $retract }. Опустіть висоту подачі.
toolpath-feed-not-above-top = Висота подачі { $feed } не вища за верх { $top }. Підніміть висоту подачі.
toolpath-bottom-not-below-top = Дно { $bottom } не нижче за верх { $top }. Опустіть дно.
toolpath-too-many-passes = Глибина { $depth } із кроком { $step } потребує забагато проходів. Введіть більший крок.
toolpath-no-holes = У циклі свердління немає жодного отвору. Виберіть хоча б один.
toolpath-drill-retract-not-above-bottom = Площина відведення { $retract } при свердлінні не вища за дно { $bottom }. Підніміть площину відведення.
toolpath-drill-start-below-retract = Початок свердління { $start } нижчий за площину відведення { $retract }. Підніміть початок.
toolpath-peck-not-positive = Клювками по { $peck } до дна не дійти. Введіть клювок, більший за нуль.
toolpath-kind-rapid = холостий хід
toolpath-kind-cut = різ
toolpath-kind-plunge = врізання
toolpath-kind-ramp = врізання по похилій
toolpath-kind-lead-in = підвід
toolpath-kind-lead-out = відвід по дотичній
toolpath-kind-retract = підйом
toolpath-motion-rapid = швидке переміщення
toolpath-motion-line = рух по прямій
toolpath-motion-arc = дуга
toolpath-move-not-finite = Рух шляху веде в точку, координата якої — не число. Повідомте про цю помилку.
toolpath-move-kind-and-motion = Рух «{ $kind }» побудовано як «{ $motion }». Повідомте про цю помилку.
toolpath-move-fed-from-nowhere = Рух «{ $kind }» побудовано раніше, ніж фрезу поставлено на місце. Повідомте про цю помилку.
toolpath-move-compensation-off-straight = Корекцію на радіус увімкнено або вимкнено на русі «{ $kind }», а не на прямому. Повідомте про цю помилку.
toolpath-move-rapid-compensated = За увімкненої корекції на радіус побудовано холостий хід. Повідомте про цю помилку.
toolpath-move-compensation-twice = Корекцію на радіус увімкнено, коли вона вже увімкнена. Повідомте про цю помилку.
toolpath-move-compensation-not-on = Корекцію на радіус вимкнено, коли вона не увімкнена. Повідомте про цю помилку.
toolpath-move-told-off-span = Лінію деталі для стійки побудовано не на її ділянці корекції. Повідомте про цю помилку.
toolpath-move-z-still-twice = Траєкторія двічі поспіль іде лише по Z з увімкненою корекцією. Повідомте про цю помилку.
toolpath-move-whole-turn = Ціле коло побудовано одним рухом. Повідомте про цю помилку.
toolpath-move-arc-off-circle = Дуга шляху починається за { $start } від свого центра, а закінчується за { $end }. Повідомте про цю помилку.
toolpath-program-no-tool = Програма ріже раніше, ніж поставлено інструмент. Спочатку додайте зміну інструмента.
toolpath-program-spindle-off = Програма ріже при зупиненому шпинделі. Спочатку ввімкніть шпиндель.
toolpath-profile-no-chains = Немає по чому вести фрезу. Виберіть контур.
toolpath-profile-side-of-open-chain = Контур { $chain } не замкнений: у нього немає ні зовнішнього боку, ні внутрішнього. Виберіть «ліворуч», «праворуч» або «по контуру».
toolpath-profile-tool-too-big = Фреза { $diameter } нічого не залишає від контуру { $chain }. Візьміть меншу фрезу або зменште припуск.
toolpath-profile-stock-on-centreline = При ході по самому контуру припуску не буває; { $stock } не підходить. Введіть припуск 0 або ріжте збоку від контуру.
toolpath-profile-lead-on-centreline = При ході по самому контуру немає боку для підводу. Приберіть підвід або ріжте збоку від контуру.
toolpath-profile-piece-not-laid = Шлях навколо контуру { $chain } не побудовано. Повідомте про цю помилку.
toolpath-profile-lead-hits-part = Підвід або відвід контуру { $chain } врізається в деталь. Зробіть його коротшим або виберіть іншу точку входу.
toolpath-profile-helix-on-centreline = Під час руху по самому контуру для спіралі немає місця. Виберіть похиле врізання або ріжте збоку від контуру.
toolpath-profile-helix-hits-part = Спіраль радіусом { $radius } біля контуру { $chain } врізається в деталь. Введіть менший радіус, виберіть похиле врізання або іншу точку входу.
toolpath-block-no-box = Заготовка не має розміру. Перевірте деталі налагодження.
toolpath-block-no-cell = Не вдалося підготувати заготовку до симуляції. Перевірте її розмір.
cam-setup-no-parts = Налагодженню потрібна хоча б одна деталь: виділіть деталі для обробки.
cam-setup-part-twice = Деталь названо в налагодженні двічі.
cam-no-such-setup = Цього налагодження в обробці вже немає.
cam-setup-unchanged = Налагодження вже таке: змінювати нічого.
cam-order-unchanged = Операції налагодження вже стоять за фрезами.
cam-kit-empty = Копія верстата або його стійки порожня. Виберіть верстат знову.
cam-kit-unchanged = Проєкт уже пишеться для цього верстата й цієї стійки.
cam-setup-place-out-of-range = Місце на столі — не далі 10 м від його середини.
cam-kit-not-held = Це налагодження бере верстат проєкту, свого не має. Верстат змінюється командою «Вибрати верстат».
cam-no-chain = Контур не йде жодним ланцюжком: виберіть ребро або грань деталі.
cam-no-rows-named = Виберіть рядки плану робіт.
cam-chains-at-levels = Ланцюжки лежать на двох висотах налагодження: одна операція ріже ланцюжки однієї висоти. Зробіть операцію на кожну висоту.
cam-part-in-setup = Деталь обробляється в налагодженні: спершу приберіть налагодження.
cam-setup-part-cut = Операція налагодження ріже цю деталь або бере від неї нуль Z: спершу приберіть операцію або залиште деталь у налагодженні.
cam-setup-margin-out-of-range = Припуск заготовки — від 0 до 1000 мм.
cam-setup-box-under-parts = Брусок заготовки менший за деталі. Збільште його або виберіть «Навколо деталей».
cam-setup-bar-under-parts = Пруток тонший за деталі або коротший за них разом із припуском зверху. Введіть більші розміри або очистьте їх.
cam-setup-body-under-parts = Тіло, взяте заготовкою, не охоплює деталі: частина їх опинилася б у повітрі. Візьміть тіло навколо деталей або інший вид заготовки.
cam-setup-stock-is-part = Тіло заготовки — одна з деталей, що обробляються. Виберіть інше тіло.
cam-setup-rest-not-before = Залишок береться лише від налагодження, яке стоїть у плані раніше за це.
cam-setup-zero-off-parts = Нуль стоїть на деталі не з цього налагодження. Виберіть нуль знову.
cam-setup-face-off-parts = Грань належить деталі не з цього налагодження. Виберіть грань деталі налагодження.
cam-sheet-thickness-out-of-range = Товщина листа — від 0,01 до 1000 мм.
cam-sheet-no-outline = Лист з ескізу не вирізати: у ньому немає жодного замкненого контуру.
cam-sheet-gone = Ескіз цього листа видалено в CAD.
cam-setup-no-such-offset = Зміщення нуля — G54 або далі.
cam-no-such-operation = Цього рядка в плані робіт уже немає.
cam-sim-stopped = Розрахунок обробки зупинено: рахується новий.
cam-operation-unchanged = Змінювати нічого: у плані робіт уже так.
cam-operation-kind-changed = Операція іншого виду: змініть її її власним інструментом.
cam-curves-cross = Контури перетинаються. Вибирайте їх по одному.
cam-no-such-tool = Операція називає інструмент, якого немає в таблиці інструментів: виберіть для неї інструмент.
cam-tool-not-fit = Інструмент не ріже те, чого просить операція: для контуру й паза виберіть кінцеву фрезу, для кишені, площадок і торцювання — з плоским торцем, для гравіювання — будь-яку фрезу, для свердління — свердло.
cam-tool-in-use = Цим інструментом ріже операція: спершу виберіть для неї інший інструмент.
cam-tool-unchanged = Інструмент уже такий: змініть розмір або виберіть іншу фрезу.
cam-tool-number-held = Номер T{ $number } вже має інша фреза таблиці: дайте цій вільний.
cam-tool-twice = Такий інструмент із тим самим номером уже є в таблиці: виберіть його для операцій.
cam-nothing-to-add = Нічого додавати: жодної операції не задано.
cam-curves-broken = Криві не йдуть встик: виберіть криву одного ланцюжка.
sketch-runs-nothing = Виберіть криві, текст або контур ескізу.
sketch-runs-two-sketches = Криві лежать у двох ескізах: виберіть криві одного ескізу.
sketch-runs-unseated = Ескіз ще не розміщено: дочекайтеся перебудови.
sketch-runs-construction = Допоміжна крива не фрезерується: виберіть криву геометрії.
sketch-runs-broken = Криві не йдуть встик: виберіть криву одного ланцюжка.
sketch-runs-not-a-spot = Отвір ставиться в точку або в ціле коло: виберіть точки, кола або ескіз.
cam-holes-two-diameters = Отвори двох діаметрів: одне свердло — один діаметр, виберіть отвори одного діаметра.
cam-drill-wider-than-hole = Свердло { $drill } ширше за отвір { $hole }: воно зіпсує деталь.
cam-tap-not-of-hole = Мітчик { $tap } не йде в отвір { $hole }: його свердлено під іншу різьбу. Виберіть мітчик під цей отвір або спершу просвердліть отвір під цей мітчик.
cam-holes-not-of-copy = Отвори взято з копії деталі, якої в обробці вже немає: виберіть їх знову.
cam-hole-not-along-z = Отвір не йде вздовж осі Z налагодження: свердліть його в налагодженні, де він стоїть вертикально.
cam-part-not-in-setup = Операція ріже деталь, якої немає в її налагодженні: додайте деталь до налагодження.
cam-chain-not-of-copy = Контур узято з копії деталі, якої в обробці вже немає: виберіть контур знову.
cam-chain-not-closed = Контур не замкнений: виберіть ребра, що йдуть по колу.
cam-chamfer-past-outline = Кінчик конуса стоїть за { $off } від кромок і не вміщується всередині цього контуру. Введіть менший виступ кінчика нижче фаски або виберіть конус із меншим майданчиком на кінчику.
cam-chain-not-level = Контур не лежить горизонтально в налагодженні: виберіть контур, паралельний столу.
cam-no-more-ids = В обробці стільки деталей, скільки вона може порахувати: приберіть непотрібні деталі.
cam-pick-not-a-part-body = Виберіть тіло деталі.
cam-body-not-built = Тіло деталі ще не побудовано: дочекайтеся перебудови деталі й повторіть.
cam-part-not-brought-in = Цієї деталі немає в обробці.
cam-step-machine = Вибрати верстат
cam-step-import = Ввезти деталі в обробку
cam-step-reimport = Ввезти деталь знову
cam-step-remove = Прибрати деталь з обробки
# The step that lays a part again.
cam-step-lay-part = Розташувати деталь
# A refusal.
cam-part-not-laid = Зсув або поворот деталі — не число. Введіть число.
cam-step-setup-add = Створити налагодження
cam-step-setup-change = Змінити налагодження
cam-step-setup-remove = Прибрати налагодження
cam-no-setup-picked = Виберіть налагодження.
cam-no-controller = Вибраної стійки немає ні серед вбудованих, ні серед ваших файлів стійок: натисніть «Вибрати верстат» і виберіть іншу.
cam-machine-gone = Вибраного верстата немає ні серед вбудованих, ні серед ваших файлів верстатів, і проєкт не має його копії: натисніть «Вибрати верстат» і виберіть інший.
cam-machine-controller-gone = Стійки, яку називає верстат, немає ні серед вбудованих, ні серед ваших файлів стійок: поверніть її файл або виправте верстат.
cam-kit-unread = Копію верстата, збережену з проєктом, не прочитати: натисніть «Вибрати верстат» і виберіть верстат знову.
cam-gcode-file = Програма G-коду
cam-no-operation-picked = Виберіть рядок плану робіт.
cam-write-no-operation = Виберіть операцію плану робіт, щоб записати її програму.
cam-setup-not-written = { $operation }: { $why } Жодну програму налагодження не записано.
cam-setup-no-operations = У налагодженні немає операцій для запису. Спочатку додайте операцію.
cam-nothing-worked = Усі операції налагодження придушені: спочатку увімкніть хоча б одну.
cam-write-left-out = Операція придушена: спочатку увімкніть її, щоб записати програму.
cam-no-row-picked = Спочатку виділіть одне налагодження або одну операцію в «Плані робіт».
cam-no-tool-picked = Виберіть інструмент таблиці.
cam-move-no-place = Відпустіть рядок вище або нижче іншого рядка або на рядку налагодження.
cam-step-contour-change = Змінити контур
cam-step-operation-remove = Прибрати з плану робіт
cam-step-operation-move = Змінити порядок робіт
cam-step-setup-move = Змінити порядок налагоджень
cam-pick-not-a-copy = Виберіть деталь на столі: вибране — не деталь, ввезена в обробку.
cam-setup-margin-not-number = Введіть припуск числом.
cam-setup-material-gone = Вибраного матеріалу більше немає в жодній бібліотеці. Виберіть інший або поверніть його бібліотеку.
cam-step-contour = Додати контур
cam-step-pocket = Додати кишеню
cam-step-pocket-change = Змінити кишеню
cam-step-slot = Додати паз
cam-step-slot-change = Змінити паз
cam-step-face = Додати торцювання
cam-step-face-change = Змінити торцювання
cam-step-flats = Додати площадки
cam-step-flats-change = Змінити площадки
cam-holes-not-a-hole = Вибране — не отвір, доступний згори налагодження: виберіть стінку або край отвору.
cam-thread-not-a-rod = Це не круглий стрижень уздовж інструмента. Виберіть стінку або край стрижня чи різьбу в отворі.
cam-step-drill = Додати свердління
cam-step-drill-change = Змінити свердління
cam-find-holes-none = Деталь не має отворів, доступних згори в цьому налагодженні.
cam-step-find-holes = Знайти отвори
cam-step-tool-remove = Прибрати інструмент з таблиці
cam-step-tool-update = Оновити інструмент з бібліотеки
cam-step-tool-number = Дати інструменту номер
cam-step-engrave = Додати гравіювання
cam-step-engrave-change = Змінити гравіювання
cam-step-v-carve = Додати V-гравіювання
cam-step-v-carve-change = Змінити V-гравіювання
cam-step-rough-3d = Чорнова 3D
cam-step-rough-3d-change = Змінити чорнову 3D
cam-step-waterline = Обхід за рівнями
cam-step-waterline-change = Змінити обхід за рівнями
cam-step-parallel = Рядки по поверхні
cam-step-parallel-change = Змінити рядки по поверхні
cam-step-project = Гравіювання по поверхні
cam-step-project-change = Змінити гравіювання по поверхні
cam-step-pencil = Прохід кутів
cam-step-pencil-change = Змінити прохід кутів
cam-surface-no-part = Не вибрано деталь або вибрано двічі: виберіть деталі
cam-surface-not-meshed = Поверхня деталі не читається: ввезіть деталь заново
cam-surface-too-many = Копії деталі разом — понад { $most } трикутників, за один раз стільки не обчислити. Зменште кількість копій або розкладіть їх на кілька операцій
cam-surface-coarse = Деталь прочитано гранями з відхиленням { $strays } від поверхні - грубіше за точність { $tolerance }: введіть точність { $least } або більше
cam-step-chamfer = Додати фаску
cam-step-chamfer-change = Змінити фаску
cam-step-manual = Додати ручний крок
cam-step-manual-change = Змінити ручний крок
cam-manual-no-setup = Спочатку налагодьте деталь: ручний крок стоїть у налагодженні.
cam-manual-blank = Напишіть, що зробити: у ручного кроку немає слів.
cam-op-setup-gone = Вибраного налагодження вже немає: виберіть інше на смузі.
cam-op-setup-not-of-part = У вибраному налагодженні немає цієї деталі: виберіть на смузі налагодження з нею.
cam-lack-part = Спочатку ввезіть деталь: натисніть «Ввезти деталь».
cam-step-setup-activate = Зробити налагодження активним
cam-step-order-by-tools = Упорядкувати операції за фрезами
cam-step-rows-carry = Перенести в інше налагодження
cam-step-rename = Перейменувати в плані робіт
cam-step-leave-out = Придушити в плані робіт
cam-step-work = Увімкнути в плані робіт
cam-step-operation-copy = Дублювати операцію
cam-step-setup-copy = Дублювати налагодження
cam-op-setup-several = В активному налагодженні немає цієї деталі, а в кількох інших є: виберіть налагодження на смузі.
cam-write-old-copy = { $why } Щоб записати за попередньою копією, клацніть рядок у «Плані робіт» правою кнопкою та виберіть «Записати програму за попередньою копією».
cam-write-clashes = { $operations }: { $why } Щоб усе ж записати, натисніть «Записати із зіткненнями» біля програми у вікні «Програми».
cam-write-clashes-checking = Шляхи ще перевіряються на зіткнення. Натисніть ще раз трохи згодом.
cam-manual-too-long = Слова ручного кроку задовгі: не більше { $most } символів.
cam-change-by-hand = Змініть фрезу на T{ $number } вручну й торкніться нею, щоб задати Z
cam-touch-on-faced = Торкніться цією фрезою зторцьованої поверхні й поставте там нуль Z
cam-touch-face-not-of-copy = Деталь змінилася, а грань для нуля Z — з її попередньої копії: відкрийте операцію й клацніть грань знову
cam-touch-face-not-up = Цієї грані фрезою не торкнутися: клацніть пласку грань, яка дивиться на шпиндель
cam-touch-face-covered = Грань для нуля Z ще під металом: жодна операція вище до неї не доходить. Перенесіть цю операцію нижче тієї, що відкриває грань, або виберіть інший нуль
cam-touch-face-cut-away = Грань для нуля Z зрізано торцюванням до цієї операції: виберіть інший нуль
cam-touch-on-face = Торкніться цією фрезою грані на висоті Z { $level } від нуля налагодження й поставте там нуль Z
cam-touch-set-back = Нуль Z знову як у налагодженні: поставте його там заново
cam-touch-set-back-faced = Нуль Z знову як у налагодженні: торкніться цією фрезою зторцьованої поверхні й поставте там Z { $level }
cam-sheet-touch-on-face = Операція { $number }: торкніться фрезою грані на висоті Z { $level } від нуля налагодження й поставте там нуль Z
cam-sheet-touch-set-back = Операція { $number }: нуль Z знову як у налагодженні, поставте його там заново
cam-sheet-touch-set-back-faced = Операція { $number }: нуль Z знову як у налагодженні, торкніться фрезою зторцьованої поверхні й поставте там Z { $level }
cam-before-this = Перед цим: { $words }
cam-after-this = Після цього: { $words }
cam-sketch-not-of-part = Ескіз не на ввезеній деталі: спершу ввезіть його деталь в обробку.
cam-cut-no-setup = Деталь не має налагодження: спершу налагодьте її.
cam-cut-parts-of-no-setup = Вибрані деталі не входять до одного налагодження: виберіть деталі одного налагодження або створіть налагодження з усіх.
cam-cut-not-number = Введіть глибину, фрезу й крок числами.
cam-cut-into-part = Фреза увійде в деталь на { $into }. Щоб зупинитися на її поверхні, поставте глибину { $depth }.
cam-cut-into-bare-part = Фреза увійде в деталь на { $into }, а заготовки над нею немає — знімати нічого. Щоб вирізати деталь, візьміть «Фрезерувати контур» зовні; щоб зробити в ній кишеню, виберіть її ребра.
cam-cut-leaves-foot = Торець фрези скруглений: унизу стінки залишиться підошва заввишки { $high }. Щоб стінка вийшла прямою, поставте «Нижче дна» { $below }.
cam-piece-let-go = { $cut } раніше вирізає це місце наскрізь без перемичок: тут уже ніщо не тримає деталь. Поставте цю операцію в плані вище або, якщо це був контур, залиште на ньому перемички.
cam-pocket-leaves-foot = Торець фрези скруглений: унизу стінки залишиться підошва заввишки { $high }. Щоб стінка вийшла прямою, поставте глибину { $depth }.
cam-pocket-own-bottoms = Кожна деталь вибирається до свого дна, показано глибину першої. Впишіть глибину, щоб вибрати всі до одного рівня.
cam-pocket-levelled = Зараз кожну деталь вибрано на свою глибину. Після Enter усі буде вибрано на одну, показану в полі.
cam-chain-pick-copy = Виберіть грань або ребра деталі на столі чи контур її ескізу.
cam-chain-two-copies = Грані й ребра взято з двох деталей: виберіть їх на одній.
cam-chain-one-face = Виберіть одну горизонтальну грань або ребра й стінки: контур іде по чомусь одному.
cam-flats-not-up = Виберіть горизонтальні грані, відкриті шпинделю: ця похила, вертикальна або дивиться вниз.
cam-flats-covered = Над вибраною гранню нависає деталь: згори фреза до неї не підійде.
cam-flats-none = У цьому налагодженні деталь не має горизонтальних площадок, відкритих згори. Переверніть деталь або візьміть іншу операцію.
cam-flats-open = Тіло деталі розімкнене на висоті площадки, і що стоїть навколо неї, невідомо. Виправте тіло в CAD і введіть деталь знову.
cam-flats-unreached = Площадок, завузьких для цієї фрези або її спіралі, лишається незайманими повністю чи частково: { $count }. Візьміть для них тоншу фрезу або інше врізання.
cam-path-rooms-uncut = Місць, куди фреза не проходить, лишається незайманими: { $count }. Візьміть тоншу фрезу або зніміть їх іншою операцією.
cam-path-drawing-off-part = Частина рисунка завдовжки { $length } лежить поза деталлю й не ріжеться.
cam-rest-after-uncut = В однієї з операцій вище в цьому налагодженні немає шляху, тому невідомо, що вона залишить. Виправте ту операцію або вилучіть її з роботи.
cam-rest-coarse = Заготовка рахується клітинками по { $cell }: для цієї фрези залишок за ними не знайти. Візьміть фрезу не меншу за { $least } або зріжте все.
cam-flats-no-face = Виділіть горизонтальні грані, які треба зняти: зараз виділено деталь повністю.
cam-flats-left-covered = Пропущено горизонтальних граней, над якими нависає деталь: { $count }.
cam-flats-hangs = Поруч із площадкою нависає деталь, і фреза там вріжеться в неї. Позначте «Лише вибрані» і візьміть інші площадки або переверніть деталь в іншому налагодженні.
cam-flats-neighbour = Поруч із площадкою стоїть інша деталь налагодження, і фреза за краєм вріжеться в неї. Візьміть тоншу фрезу або розсуньте деталі.
cam-aside-neighbour = У заготовці стоїть інша деталь налагодження, і проходи до краю вріжуться в неї. Поставте «Проходи вбік» «Один».
cam-curves-open = Контур розімкнений. Замкніть його в ескізі або фрезеруйте по ньому паз.
cam-curves-mixed = Для однієї операції візьміть або ескіз, або саму деталь.
cam-copy-drawing = Деталь ще малюється: зачекайте мить.
cam-copy-undrawn = Деталь не вдалося намалювати: завезіть її знову.
cam-chain-face-not-flat = Грань не пласка: виберіть пласку грань або ребра навколо неї.
toolpath-deeper-than-flutes = Глибина { $depth } більша за різальну частину ({ $length }). Візьміть довший інструмент або мілкіше дно.
toolpath-tool-number-past-most = Номер інструмента не більший за { $most }. Введіть менший номер.
toolpath-tip-angle-out-of-range = Кута заточування { $angle }° не буває у свердла. Введіть кут більший за 0° і менший за 180°.
toolpath-not-end-mill = Ця операція ріже кінцевою фрезою — плоскою, сферичною або з радіусом: виберіть для неї таку.
toolpath-not-twist-drill = Свердління йде свердлом: виберіть для нього свердло.
toolpath-not-cone = V-гравіювання і фаска ріжуть конусом — V-фрезою або фасковою фрезою: виберіть для неї таку.
toolpath-not-hole-cutter = Свердління подає інструмент уздовж осі — свердло, центрувальне свердло, зенківку, мітчик, розвертку або цековку: виберіть для нього такий.
toolpath-not-thread-mill = Різьбу фрезерує різьбова фреза: виберіть для неї різьбову фрезу.
toolpath-cycle-not-of-cutter = Цей цикл не пасує інструменту: мітчик іде циклом нарізання, розвертка виходить на подачі, центрування — за один хід. Виберіть цикл за інструментом.
toolpath-pitch-out-of-range = Крок { $pitch } не пасує інструменту діаметром { $diameter }. Введіть крок більший за нуль і менший за діаметр.
toolpath-no-rows = Багатониткова різьбова фреза має хоча б один ряд зубів. Введіть кількість рядів.
toolpath-across-out-of-cone = Конус діаметром { $diameter } не стане завширшки { $across } у гирлі. Введіть ширину більшу за площадку вістря і не більшу за діаметр або виберіть ширший інструмент.
toolpath-pitch-not-of-cutter = Зуби цієї різьбової фрези стоять через { $cutter } і не ріжуть різьбу з кроком { $thread }. Виберіть однониткову різьбову фрезу або фрезу цього кроку.
toolpath-chamfer-not-positive = Фаска шириною { $width } нічого не зрізає. Введіть ширину більше нуля.
toolpath-tip-offset-below-zero = Кінчик не може стояти на { $offset } вище фаски. Введіть нуль або більше.
toolpath-corner-past-radius = Заокруглення { $corner } не вміщується в торцеву фрезу радіуса { $radius }. Введіть заокруглення більше 0 і не більше радіуса.
toolpath-included-angle-out-of-range = Кута { $angle }° між гранями не буває у конічної фрези. Введіть кут більший за 0° і менший за 180°.
toolpath-face-lead-out-of-range = Кута в плані { $angle }° не буває у торцевої фрези. Введіть кут від 10° до 90°.
toolpath-tip-past-diameter = Площадка { $tip } на вістрі не вміщується у фрезу діаметром { $diameter }. Введіть площадку від 0 до меншої за діаметр.
toolpath-no-cutting-data = У матеріалу немає режимів для: { $class } з цього матеріалу фрези. Виберіть інший матеріал або введіть оберти й подачу.
toolpath-no-spindle-max = Матеріал просить частку найбільших обертів шпинделя, а верстат їх не називає. Виберіть верстат або введіть оберти.
toolpath-rates-not-positive = Глибина, ширина різу чи числа матеріалу не дають обертів і подачі більших за нуль. Перевірте їх.
toolpath-tap-past-feed = Мітчик із кроком { $pitch } іде вниз на крок за оберт: на найнижчих обертах шпинделя йому потрібна подача більша за ту, що верстат дає вниз, { $feed } мм/хв, і різьба зірветься. Наріжте різьбу різьбовою фрезою або виберіть верстат із нижчими обертами.
toolpath-material-no-cutting = У матеріалу немає режимів: задайте режими хоча б для одного класу фрез.
toolpath-material-table = Таблиця подачі на зуб для класу «{ $class }» не читається: задайте рядки за зростанням діаметра, нижню межу не вищу за верхню, усі числа більші за 0.
toolpath-material-spindle = Оберти для класу «{ $class }» задано числом не більшим за 0 або часткою більшою за 1: введіть швидкість, оберти більші за 0 або частку до 1.
toolpath-material-plunge = Врізання для класу «{ $class }» — не частка подачі: введіть частку більшу за 0 і до 1.
toolpath-material-twice = У матеріалу два набори режимів для класу «{ $class }» одного матеріалу фрези: залиште один.
toolpath-material-no-source = Режими для класу «{ $class }» не називають джерела: зазначте, звідки числа.
toolpath-class-end-mill = кінцеві фрези
toolpath-class-cone = конічні фрези
toolpath-class-drill = свердла
toolpath-class-tap = мітчики
toolpath-class-reamer = розвертки
toolpath-class-thread-mill = різьбові фрези
toolpath-stepover-not-positive = Крок убік { $stepover } нічого не вибере. Введіть крок більший за нуль.
toolpath-stepover-past-ring = Крок убік { $stepover } залишить гребені між кільцями: для цієї фрези він не більший за { $most }, половину плоскої частини торця.
toolpath-stepover-past-row = Крок убік { $stepover } залишить смуги між рядками: для цієї фрези він не більший за { $most }, плоску частину торця.
toolpath-stock-past-tool = Припуск { $stock } виводить центр фрези за стінки (радіус { $radius }). Введіть припуск більший за мінус радіус.
toolpath-pocket-tool-too-big = Фреза { $diameter } ніде не вміщується в кишеню. Візьміть меншу фрезу або зменште припуск.
toolpath-pocket-helix-too-wide = Спіраль радіусом { $radius } не вміщується в кишеню. Введіть менший радіус або виберіть похиле врізання.
toolpath-pocket-lead-hits-wall = Підвід або відвід не вміщується біля стінок кишені. Введіть менший розмір або виберіть «Немає».
toolpath-pocket-compensation-needs-lead = Корекція на радіус вмикається на підводі й вимикається на відводі. Виберіть підвід і відвід прямий або дугою.
toolpath-pocket-compensation-with-relief = З корекцією на радіус не можна різати підрізання внутрішніх кутів. Виберіть заокруглені кути або корекцію в САМ.
toolpath-pocket-compensation-gouges = Стійка не зможе змістити стінки кишені на радіус фрези { $diameter }: внутрішня дуга чи кут тісніші за фрезу. Візьміть меншу фрезу або корекцію в САМ.
toolpath-pocket-no-room-to-enter = У кишені немає місця, щоб фреза спустилася по колу радіусом { $radius }. Виберіть вибірку кільцями.
toolpath-pocket-no-regions = Фрезерувати нічого. Виберіть замкнений контур.
toolpath-pocket-too-many-rings = Кишені знадобиться понад { $most } кілець. Введіть більший крок убік.
toolpath-pocket-too-many-steps = Адаптивній вибірці знадобиться понад { $most } кроків. Введіть більше оптимальне навантаження.
toolpath-pocket-piece-not-laid = Шлях кишені не побудовано. Повідомте про цю помилку.
toolpath-rest-nothing-left = Операції вище нічого тут не залишили. Візьміть меншу фрезу, введіть більшу глибину або зріжте все.
toolpath-rest-not-reached = Фреза { $diameter } не проходить до того, що тут залишилося. Візьміть тоншу фрезу.
toolpath-rest-no-finish = Чистовий прохід обходить усю стінку, а тут зрізається лише залишок. Вимкніть чистовий прохід або зріжте все.
toolpath-rest-no-leads = Підведення й відведення кладуться на цілі кільця, а тут зрізається лише залишок. Виберіть «Немає» для підведення й відведення або зріжте все.
toolpath-rest-no-compensation = Корекція на радіус іде вздовж цілих стінок, а тут зрізається лише залишок. Виберіть корекцію «У САМ» або зріжте все.
toolpath-rest-no-relief = Розвантаження кутів обходить усю стінку, а тут зрізається лише залишок. Вимкніть розвантаження або зріжте все.
toolpath-carve-no-regions = Нічого вирізати. Виберіть замкнений контур, область або текст.
toolpath-carve-too-many-places = Контури довелося б обійти більш ніж у { $most } місцях. Повідомте про цю помилку.
toolpath-carve-floor-too-wide = Дно ширше за конус зайняло б більше { $most } кілець. Введіть меншу глибину або виберіть дно кишенею, а літери виріжте окремо.
toolpath-bore-no-holes = Немає отвору для розточування. Виберіть круглі отвори.
toolpath-bore-tool-not-narrower = Фреза { $tool } не обійде отвір { $hole }. Виберіть вужчу фрезу або просвердліть отвір.
toolpath-bore-core-stands = Розточування лише по стінці залишить стрижень на дні глухого отвору { $hole }. Розточіть отвір цілком або виберіть ширшу фрезу.
toolpath-bore-too-steep = Крок { $pitch } на колі радіуса { $radius } крутіший, ніж фреза йде вниз. Введіть менший крок.
toolpath-bore-too-many-rings = Отвір зайняв би більше { $most } кілець. Виберіть ширшу фрезу.
toolpath-thread-no-threads = Немає різьби для фрезерування. Виберіть круглі отвори.
toolpath-thread-cutter-too-wide = Різьбофреза { $cutter } не обійде отвір { $hole }. Виберіть вужчу різьбофрезу.
toolpath-thread-no-depth = Різьба { $major } не ширша за отвір { $hole }. Введіть більшу різьбу або просвердліть менший отвір.
toolpath-thread-rod-too-thin = Стрижень { $rod } не ширший за дно різьби { $minor }. Введіть меншу різьбу або виберіть ширший стрижень.
toolpath-thread-tip-fills-hole = Кінчик різьбофрези нижчий за її зубці на { $tip }, а глибина отвору { $depth }. Виберіть різьбофрезу із зубцями ближче до кінця.
toolpath-thread-passes-out-of-range = Кількість проходів { $passes } поза допустимим. Введіть від 1 до { $most }.
toolpath-thread-too-many-turns = Різьба зайняла б більше { $most } витків. Введіть крупніший крок або коротшу різьбу.
toolpath-face-too-many-rows = Торцюванню знадобиться понад { $most } рядків. Введіть більший крок убік.
toolpath-finish-not-positive = Чистовому проходу потрібна товщина шару більша за 0. Задано { $stock }.
toolpath-finish-past-ring = Припуск на чистовий { $stock } залишить на дні гребінь уздовж стінок: для цієї фрези він не більший за { $most }, половину плоскої частини торця.
toolpath-slot-narrower-than-tool = Паз завширшки { $width } вужчий за фрезу { $diameter }: візьміть тоншу фрезу або ширший паз.
toolpath-wide-slot-needs-flat = У фрези сферичний торець: у пазу, ширшому за неї, вона залишить на дні гребені. Візьміть кінцеву фрезу з плоским торцем або введіть ширину паза, рівну діаметру фрези.
toolpath-overcut-below-zero = Нижче дна фреза йде на 0 або більше. Задано { $overcut }.
toolpath-tabs-of-nothing = Перемичкам потрібні кількість від 1, ширина й висота більші за 0.
toolpath-tabs-past-depth = Перемички висотою { $height } не дадуть прорізати глибину { $depth }. Введіть меншу висоту.
toolpath-profile-tabs-too-many = Перемички займають понад половину контуру. Введіть їх менше або вужчі чи візьміть тоншу фрезу.
toolpath-profile-too-many-aside = Проходам убік знадобиться понад { $most } кілець. Введіть більший крок убік.
toolpath-profile-compensation-on-centreline = Корекції на радіус потрібна фреза збоку від контуру. Виберіть зовні, всередині, ліворуч чи праворуч або корекцію в САМ.
toolpath-profile-compensation-needs-lead = Корекція на радіус вмикається на підводі й вимикається на відводі. Виберіть підвід і відвід прямий або дугою.
toolpath-profile-compensation-with-relief = З корекцією на радіус не можна різати підрізання внутрішніх кутів. Виберіть заокруглені кути або корекцію в САМ.
toolpath-profile-compensation-with-tabs = З корекцією в стійці не можна піднятися на перемичку в куті, де починається контур. Виберіть іншу точку входу, зробіть перемички вужчими або виберіть корекцію в САМ чи на знос.
toolpath-profile-compensation-gouges = Стійка не зможе змістити контур { $chain } на радіус фрези { $diameter }: внутрішня дуга чи кут тісніші за фрезу. Візьміть меншу фрезу або корекцію в САМ.

tooling-not-a-file = Бібліотека фрез чи матеріалів — один файл, не тека.
tooling-too-big = Бібліотека більша за { $limit } байтів: її не прочитано.
tooling-not-text = Бібліотека не текст: відкрийте її в текстовому редакторі й збережіть в UTF-8.
tooling-not-ron = Бібліотека не читається в рядку { $line }, стовпці { $column }: { $wrong }.
tooling-newer = Бібліотека формату { $format }, новішого, ніж читає програма: оновіть програму.
tooling-bad-id = Ідентифікатор бібліотеки порожній або з пробілами по краях: задайте його.
tooling-bad-key = Ключ «{ $key }» — не ключ: використовуйте малі латинські літери, цифри й дефіси.
tooling-key-twice = У двох записів бібліотеки ключ «{ $key }»: дайте кожному свій.
tooling-not-written = Бібліотеку не вдалося записати текстом.
tooling-cutter-refused = Фреза «{ $key }»: { $why }
tooling-material-unread = Матеріал «{ $key }»: { $why }
cam-tool-gone = Вибраного інструмента більше немає ні в таблиці, ні на полиці: виберіть інший.
post-number-axis = координата
post-number-feed = подача
post-number-spindle = оберти шпинделя
post-number-dwell = час витримки
post-block-start = Блок початку
post-block-safe-start = Блок безпечного початку
post-block-tool-change = Блок зміни інструмента
post-block-end = Блок кінця
post-plane-xy = XY
post-plane-xz = XZ
post-plane-yz = YZ
post-cycle-drill = свердління
post-cycle-drill-dwell = свердління з витримкою
post-cycle-peck = свердління з виведенням свердла
post-cycle-chip-break = свердління з ламанням стружки
post-cycle-tap = нарізання різьби мітчиком
post-cycle-tap-left = нарізання лівої різьби мітчиком
post-cycle-feed-out = розвертання з виходом на подачі
post-cycle-feed-out-dwell = розвертання з паузою і виходом на подачі
post-coolant-flood = охолодження поливом
post-coolant-mist = охолодження туманом
post-controller-not-a-file = Стійка — це один файл, а не тека. Виберіть сам файл стійки.
post-controller-too-big = Файл стійки більший за { $limit } байт. Виберіть файл стійки, а не інший файл.
post-controller-not-text = Файл стійки не текстовий. Виберіть файл стійки, збережений як текст.
post-controller-not-ron = Файл стійки не читається, рядок { $line }, стовпець { $column }: { $wrong }.
ron-file-unknown-word = тут немає слова { $word }, можна лише { $known }
ron-file-missing-field = у записі, що тут закінчується, бракує { $field }
ron-file-field-twice = { $field } задано двічі
ron-file-spelling = перевірте дужки, коми, лапки та саме значення
ron-file-too-big = Файл більший за { $limit } байтів: його не прочитано.
ron-file-not-text = Файл - не текст: відкрийте його в текстовому редакторі й збережіть як UTF-8.
ron-file-not-ron = Файл не читається в рядку { $line }, стовпці { $column }: { $wrong }.
post-controller-bad-id = Стійка не має ідентифікатора, за яким її впізнати. Задайте його у файлі.
post-controller-bad-extension = У розширенні файлу стійки можуть бути лише літери та цифри. Виправте розширення у файлі.
post-controller-bad-file-name = Імена файлів мають починатися щонайменше з двох латинських літер і лишати після них місце для восьми символів. Виправте `file_name` у файлі.
post-controller-bad-number-format = Формат «{ $role }» просить більше шести знаків після крапки або жодної цифри до неї. Виправте формат у файлі.
post-controller-template-unclosed = { $block }, рядок { $line }: дужка біля символу { $at } не закрита. Закрийте її у файлі.
post-controller-template-stray-brace = { $block }, рядок { $line }: закривна дужка біля символу { $at } не має відкривної. Приберіть дужку з файлу.
post-controller-template-unknown = { $block }, рядок { $line }: підстановки { $name } немає. Виправте назву у файлі.
post-controller-call-unclosed = Виклик циклу «{ $cycle }»: дужка біля символу { $at } не закрита. Закрийте її у файлі.
post-controller-call-stray-brace = Виклик циклу «{ $cycle }»: закривна дужка біля символу { $at } не має відкривної. Приберіть дужку з файлу.
post-controller-call-unknown = Виклик циклу «{ $cycle }»: значення { $name } у цього циклу немає. Виправте назву у файлі.
post-controller-sweep-out-of-range = Найширша дуга одного кадру має бути більшою за 0 і не більшою за 360 градусів. Виправте її у файлі.
post-controller-sag-not-positive = Відхилення дуг, записаних відрізками, має бути більшим за нуль. Виправте його у файлі.
post-controller-bad-line-numbers = Номерам кадрів потрібен крок більший за нуль і перший номер не вищий за найбільший. Виправте їх у файлі.
post-controller-bad-program-number = У номері програми не більше десяти цифр, а найбільший номер більший за нуль. Виправте його у файлі.
post-controller-bad-replacement = Заміна забороненого символу примітки має друкуватися й не бути сама забороненою. Виправте її у файлі.
post-refused-arc-not-writable = Стійка не записує дугу в площині { $plane }. Виберіть стійку, яка її записує, або дозвольте записувати дуги відрізками.
post-refused-arc-too-many-pieces = Дуга зайняла б більше { $most } кадрів. Дозвольте ширшу дугу в одному кадрі або більше відхилення дуг, записаних відрізками.
post-refused-out-of-order = У програмі операції порушено порядок ходів. Повідомте про цю помилку.
post-refused-cycle-not-writable = Стійка не виконує цикл «{ $cycle }». Дозвольте стійці записувати цикл ходами.
post-refused-number-out-of-format = Число { $value } ({ $role }) довше, ніж читає стійка. Виберіть стійку, яка читає більше цифр, або посуньте деталь ближче до нуля.
post-refused-line-too-long = У рядку { $line } символів: { $length }, а стійка читає не більше { $max }. Скоротіть назву операції або блок стійки.
post-refused-line-numbers-exhausted = У програмі більше кадрів, ніж номерів до { $max }. Дозвольте починати номери знову або розділіть операцію.
post-refused-program-number = Номер програми { $number } вищий за найбільший для стійки, { $max }. Виберіть номер не вищий за { $max }.
post-refused-coolant-not-writable = Стійка не має слова для «{ $coolant }». Вимкніть охолодження або виберіть стійку, яка має це слово.
post-refused-offset-not-writable = Стійка не має зміщення з номером { $index }. Виберіть зміщення, яке стійка має.
post-refused-compensation-not-read = Стійка не читає корекцію на радіус (G41, G42). Виберіть для контуру корекцію в САМ або стійку, яка її читає.
post-refused-no-tool = { $block } називає інструмент, а програма інструмент не змінює. Додайте зміну інструмента або приберіть його з блоку.
post-refused-no-spindle-speed = { $block } називає оберти шпинделя, а програма шпиндель не вмикає. Увімкніть шпиндель або приберіть оберти з блоку.
post-controller-bad-offsets = Нумерованим зміщенням потрібна кількість більша за нуль і номери не вищі за 65535. Виправте їх у файлі.
cam-machine-generic-router = Фрезер (будь-якого розміру)
cam-machine-generic-mill = Фрезерний верстат (будь-якого розміру)
cam-machine-typical-3018 = Настільний 3018 (типовий)
cam-machine-typical-hobby = Хобі-портал (типовий)
cam-machine-typical-workshop = Портал майстерні (типовий)
cam-machine-typical-bench-mill = Настільний фрезерний (типовий)
cam-machine-typical-vmc = Обробний центр (типовий)
toolpath-class-single-flute = однозубі фрези
toolpath-class-compression = компресійні фрези
toolpath-class-ball = сферичні фрези
toolpath-remark-from-preset = Режими взято з власних режимів фрези.
toolpath-remark-spindle-held = Фреза просить { $asked } об/хв, верстат дає { $held }: подачу пораховано за його обертами.
toolpath-remark-spindle-assumed = Оберти верстата невідомі: матеріал просить { $asked } об/хв, запропоновано { $held }. Виберіть верстат командою «Вибрати верстат».
toolpath-remark-too-fast = Найменші оберти шпинделя — { $held }, а цьому матеріалу треба { $asked }: фреза згорить. Виберіть меншу фрезу або повільніший шпиндель.
toolpath-remark-feed-held = Фреза просить подачу { $asked } мм/хв, верстат дає { $held }.
toolpath-remark-chip-thin = Стружка { $chip } тонша за { $low }: фреза треться, а не ріже. Зменште оберти або збільште подачу.
toolpath-body-not-positive = Розмір інструмента — { $size }. Введіть розмір більший за 0.
toolpath-shorter-than-flutes = Довжина інструмента { $length } менша за довжину його зубів { $flutes }. Введіть більшу довжину.
toolpath-preset-twice = Два режими фрези задано для одного матеріалу. Виберіть для одного з них інший.
toolpath-preset-refused = Режим фрези не читається. Впишіть його числа знову.
toolpath-preset-chip = Стружка в режимі фрези не читається: задайте найтоншу не товщою за найтовщу, обидві більші за 0.
toolpath-preset-spindle = Швидкість у режимі фрези не читається: задайте швидкість або оберти більші за 0 або частку більшу за 0 і не більшу за 1.
toolpath-preset-plunge = Врізання в режимі фрези не читається: задайте частку подачі більшу за 0 і не більшу за 1.
machine-problem-not-a-file = Верстат — це один файл, а не тека. Виберіть сам файл верстата.
machine-problem-too-big = Файл верстата більший за { $limit } байт. Виберіть файл верстата, а не інший файл.
machine-problem-not-text = Файл верстата не текстовий. Виберіть файл верстата, збережений як текст.
machine-problem-not-ron = Файл верстата не читається, рядок { $line }, стовпець { $column }: { $wrong }.
machine-problem-newer = Файл верстата у форматі { $format } новішої програми. Оновіть програму, щоб прочитати його.
machine-problem-bad-id = Верстат не має ідентифікатора, за яким його впізнати. Задайте його у файлі.
machine-problem-bad-controller = Верстат не називає стійку. Вкажіть у файлі ідентифікатор його стійки.
machine-problem-travel-not-positive = Хід осі має бути більшим за нуль. Виправте його у файлі.
machine-problem-plate-not-positive = Розмір столу має бути більшим за нуль. Виправте його у файлі.
machine-problem-spindle-range-bad = Оберти шпинделя мають бути більшими за нуль, найменші — не вищими за найбільші. Виправте їх у файлі.
machine-problem-rate-not-positive = Холоста або найбільша робоча подача має бути більшою за нуль. Виправте її у файлі.
machine-problem-no-pockets = Змінювачу інструмента потрібне хоча б одне гніздо. Виправте це у файлі.
machine-problem-change-time = Час зміни інструмента має бути більшим за нуль секунд. Виправте це у файлі.
machine-problem-nose-bad = Ніс шпинделя у файлі: { $why } Виправте це у файлі.
cam-path-past-travel = Шлях іде на { $path } по { $axis }, далі за хід осі { $travel }. Розділіть роботу на налагодження або виберіть більший верстат.
cam-speed-past-spindle = Шпинделю задано { $speed } об/хв, поза його діапазоном { $min }-{ $max } об/хв. Змініть оберти операції.
cam-feed-past-machine = Подача { $feed } мм/хв по { $way } швидша, ніж верстат подає там, { $most } мм/хв. Зменште подачу операції.
cam-tool-past-pockets = Інструмент { $number } поза межами магазину { $pockets ->
    [one] на { $pockets } гніздо
    [few] на { $pockets } гнізда
   *[many] на { $pockets } гнізд
}. Виберіть номер до { $pockets }.
cam-tool-not-of-library = Інструмент узято не з бібліотеки: змініть його на смузі операції.
cam-tool-library-gone = Бібліотеки, з якої взято інструмент, або її фрези більше немає на полиці.

## Clamps, holders and collisions of the Machining

cam-no-such-fixture = Цього притиску в обробці вже немає.
cam-fixture-unchanged = Притиск уже такий: змінювати нічого.
cam-part-is-fixture = Ця деталь тримає заготовку як притиск. Спершу приберіть притиск.
cam-fixture-size-out-of-range = Розмір { $size } не підходить: він має бути більшим за нуль і не більшим за { $most }.
cam-fixture-too-far = Притиск стоїть за { $off } від заготовки — далі за будь-який стіл. Поставте його ближче.
cam-fixture-inside-stock = Притиск стоїть усередині заготовки. Планку ставлять на заготовку, губку й болт — поруч із нею.
cam-fixture-copy-machined = Ця деталь обробляється в налагодженні, притиском вона бути не може. Ввезіть тіло притиску окремо.
cam-step-fixture-add = Поставити притиск
cam-step-fixture-change = Змінити притиск
cam-step-fixture-remove = Прибрати притиски
toolpath-holder-empty = В оправки немає ступенів.
toolpath-holder-too-many-steps = В оправки { $count } ступенів, допустимо не більше { $most }.
toolpath-holder-step-not-positive = Розмір оправки { $size } має бути більшим за нуль.

## Програми обробки

cam-program-number-range = Номер { $number } не підходить: номер програми — від 1 до 99999.
cam-program-empty = У програмі немає жодної операції: позначте хоча б одну або видаліть програму.
cam-program-not-of-setup = Ця операція з іншого налагодження: програма містить лише операції свого налагодження.
cam-program-gone = Цієї програми в обробці більше немає.
cam-program-unchanged = Програма вже така: змінювати нічого.
cam-program-setup-changed = Програма лишається у своєму налагодженні: додайте програму в іншому налагодженні.
cam-programs-folder-not-beside = Тека програм має лежати поруч із файлом проєкту, не вище восьми тек від нього.
cam-programs-folder-unchanged = Програми й так записуються в цю теку.
cam-step-program-add = Додати програму
cam-step-program-change = Змінити програму
cam-step-program-remove = Видалити програми
cam-step-programs-folder = Вибрати теку програм

## Карта налагодження

cam-sheet-file = Карта налагодження
cam-sheet-title = { $setup } - карта налагодження
cam-sheet-project = Проєкт
cam-sheet-machine = Верстат
cam-sheet-controller = Стійка
cam-sheet-programs = Програми
cam-sheet-day = Записано
cam-sheet-language = uk
cam-sheet-waits = Карта налагодження запишеться сама, щойно будуть готові траєкторії й малюнки.
cam-sheet-drawing = Карта налагодження: готово { $done } з { $of } траєкторій і малюнків
cam-sheet-busy = Ще малюється карта іншого налагодження ({ $done } з { $of }). Запишіть цю після неї.
cam-sheet-picture-refused = Малюнок налагодження не намальовано: { $why }
cam-sheet-stock-zero = Заготовка і нуль
cam-sheet-stock-size = Заготовка
cam-sheet-length = { $value }
cam-sheet-material = Матеріал
cam-sheet-material-none = Не вибрано
cam-sheet-zero = Нуль деталі
cam-sheet-offset = Зміщення нуля
cam-sheet-side = Обробка
cam-sheet-side-top = Зверху деталі
cam-sheet-side-bottom = Знизу деталі, перевернутої
cam-sheet-picture-corner = Заготовка на столі, з переднього кута
cam-sheet-picture-top = Заготовка на столі, згори
cam-sheet-operations = Операції
cam-sheet-tools = Інструменти
cam-sheet-operation-count = Операцій
cam-sheet-tool-count = Інструментів
cam-sheet-time-total = Розрахунковий час
cam-sheet-time-cutting = Різання
cam-sheet-time-rapids = Холості ходи
cam-sheet-time-not-counted = Не враховано
cam-sheet-time-changes = Зміни інструмента
cam-sheet-changes-told = { $count }, разом { $time }
cam-sheet-changes-untold = { $count }, їхній час не враховано: у верстата не сказано, скільки триває зміна
cam-sheet-changes-no-machine = { $count }, їхній час не враховано: верстат не вибрано
cam-sheet-not-counted = Ручні кроки
cam-sheet-col-number = №
cam-sheet-col-operation = Операція
cam-sheet-col-tool = Інструмент
cam-sheet-col-spindle = Шпиндель
cam-sheet-col-feed = Подача
cam-sheet-col-plunge = Врізання
cam-sheet-col-bottom = Нижня Z
cam-sheet-col-coolant = Охолодження
cam-sheet-col-time = Час
cam-sheet-col-tool-number = №
cam-sheet-col-cutter = Фреза
cam-sheet-col-reach = Глибина від верху
cam-sheet-col-stickout = Виліт
cam-sheet-col-operations = Операції
cam-sheet-rpm = { $value } об/хв
cam-sheet-feed = { $value } мм/хв
cam-sheet-tool-number = T{ $number }
cam-sheet-stickout-untold = Не задано
cam-sheet-stickout-short = T{ $number } виступає на { $told }, а ріже на { $reach } нижче верху заготовки: висуньте її з цанги далі
cam-sheet-before = Перед операцією { $number }: { $words }
cam-sheet-touch-on-faced = Операція { $number }: торкніться фрезою зторцьованої поверхні й поставте там нуль Z
cam-sheet-change-by-hand = Фрези змінюються вручну: кожною новою фрезою торкніться, щоб задати Z, — її виліт із цанги інший
cam-sheet-checked-by = Налагодив
cam-sheet-count = { $count }
cam-sheet-setup = Налагодження
cam-sheet-side-face = Вибрана грань деталі
cam-sheet-stock-kind = Вид заготовки
cam-sheet-nothing-worked = У налагодженні немає операцій для обробки: карта налагодження була б порожньою. Додайте операцію або поверніть її в роботу.
cam-sheet-path-missing = Траєкторія однієї з операцій налагодження ще не готова: карта налагодження чекає на неї.

## Шаблони операцій
tooling-record-refused = Запис «{ $key }»: { $why }
cam-template-no-operation = У шаблоні має бути хоча б одна операція: виділіть операції плану.
cam-template-too-many = У шаблоні не більше { $most } кроків.
cam-template-holds-geometry = Крок { $step } шаблону зберігає геометрію деталі.
cam-template-step-refused = Крок { $step } шаблону: { $why }
cam-step-lay-template = Застосувати шаблон

## Копії операцій
cam-copies-bad = Копій операції — від 2 до { $most }, з ненульовим кроком або кутом.
cam-aside-copied = Контур із проходами до краю заготовки ріжеться один раз: на копії він зрізав би решту копій. Поставте «Проходи вбік» «Один» або зніміть заготовку іншою операцією.
cam-step-change-copies = Масив
toolpath-moved-mirrored = Копію траєкторії не можна віддзеркалити: попутне фрезерування стало б зустрічним.

# The surface of the parts a cutter is dropped onto
toolpath-surface-no-triangles = У деталей налагодження немає поверхні для обробки. Виберіть деталь із тілом.
toolpath-surface-not-finite = У трикутника { $triangle } деталі зіпсована вершина. Імпортуйте деталь заново.
toolpath-surface-no-cutter = Такий від'ємний припуск більший за саму фрезу. Введіть значення ближче до нуля.
toolpath-surface-no-tolerance = Допуск має бути більшим за нуль.
toolpath-surface-no-box = Область обробки не має розміру. Перевірте деталь і заготовку.
toolpath-surface-too-fine = Допуск { $tolerance } надто дрібний для такої великої області. Збільште допуск.
toolpath-surface-loop = Контур рівня не вдалося замкнути. Трохи змініть допуск і повідомте про цю деталь.
toolpath-stopped = Розрахунок шляху зупинено.

# The finishing of a surface by levels and along its joints
toolpath-slopes-out-of-range = Ухили від { $from } до { $to } не утворюють діапазон. Введіть їх по порядку, від 0 до 90 градусів.
toolpath-scallop-out-of-range = Висота гребінця { $height } поза допустимими значеннями. Введіть значення від { $least } до { $most }.
toolpath-leave-below-zero = Припуск { $leave } менший за нуль: введіть 0 або більше
toolpath-passes-past-most = Збоку від кута кладеться не більше { $most } проходів
toolpath-corner-out-of-range = Кут { $corner } задати не можна. Введіть кут від { $least } до { $most }.
toolpath-part-over-retract = Деталь піднімається до { $part }, вище висоти початку подачі { $feed }. Підніміть площину відведення.
toolpath-waterline-nothing-steep = У заданих висотах немає стінок з ухилом від { $from } до { $to }. Розширте діапазон ухилів або опустіть низ.
toolpath-waterline-piece-not-laid = Контур рівня не вдалося побудувати. Трохи змініть точність і повідомте про цю деталь.
toolpath-pencil-no-joint = Фреза дістає в усі внутрішні кути. Візьміть більшу фрезу або введіть більший кут.
toolpath-stepover-past-tool = Крок убік { $stepover } залишить смуги між рядками: для цієї фрези він не більший за { $most }.
toolpath-engraved-depth-not-positive = Глибина гравіювання { $depth } нічого не зріже. Введіть глибину, більшу за нуль.
toolpath-taper-out-of-range = Кут конуса { $taper } не підходить до кульки { $ball }. Введіть кут, більший за 0 і менший за 90 градусів, і кульку, меншу за діаметр фрези.
toolpath-parallel-nothing = У вибраному діапазоні нахилу немає поверхні. Змініть найменший і найбільший нахил.
toolpath-parallel-too-many-rows = На поверхню потрібно понад { $most } рядків. Збільште крок або висоту гребінця.
toolpath-project-off-part = Жодна крива не лежить над деталлю. Виберіть криві над її поверхнею.
toolpath-rough-nothing-to-cut = Між висотами над деталлю немає матеріалу. Перевірте висоти, заготовку та припуск.
toolpath-rough-not-reached = Фреза { $diameter } не проходить до решти матеріалу. Візьміть меншу фрезу.
toolpath-rough-fine-step-past-step = Дрібний крок { $fine } не менший за крок за глибиною { $step }. Введіть менший.
toolpath-rough-too-many-levels = У чорновій більше { $most } рівнів. Введіть більший крок за глибиною.
toolpath-rough-stepover-leaves-ridges = За кроку вбік { $stepover } заокруглення фрези лишає високі гребені. Введіть { $most } або менше.
