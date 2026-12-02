### Слова модели: имена записей и операций, имена шагов отмены, отказы документа, перестроения, файлов, сеанса
### и сцены.
### Ключи слева — идентификаторы, их не переводить. Значения справа — то, что видит человек.

## qymcad-doc — имена записей и родов операций

# Слова рода записи, у которой нет своего имени.
record-external-ref = Ссылка на другую деталь
record-sketch-point = Точка эскиза
record-sketch-curve = Кривая эскиза
record-constraint = Связь
record-figure = Фигура
record-sketch-pattern = Массив в эскизе
record-sketch-mirror = Зеркало в эскизе
record-text = Текст
record-note = Заметка
record-projection = Проекция
record-offset = Эквидистанта
record-contour = Контур

# Имя, которое дала программа: род записи как он есть и её номер («Вращательное 2»).
name-auto-kind = { $kind } { $ordinal }
name-auto-sketch = Эскиз { $ordinal }
name-auto-part = Деталь { $ordinal }
name-auto-assembly = Сборка { $ordinal }
name-auto-body = Тело { $ordinal }
name-auto-node = Операция { $ordinal }
name-auto-plane = Плоскость { $ordinal }
name-auto-point = Точка { $ordinal }
name-auto-axis = Ось { $ordinal }
name-auto-joint = Сопряжение { $ordinal }
name-auto-connector = Опора { $ordinal }
name-auto-mate = Связь { $ordinal }
name-auto-relation = Отношение { $ordinal }
name-auto-comp-pattern = Массив компонентов { $ordinal }
name-auto-param = Параметр { $ordinal }

# Имя рода операции ленты.
feature-sketch = Эскиз
feature-plane = Плоскость
feature-point = Точка
feature-axis = Ось
feature-prism = Выдавливание
feature-revolve = Вращение
feature-sweep = Протягивание
feature-loft = Лофт
feature-primitive = Примитив
feature-fillet = Скругление
feature-chamfer = Фаска
feature-shell = Оболочка
feature-draft = Уклон
feature-hole = Отверстие
feature-thread = Резьба
feature-auger = Шнек
feature-push-face = Тянуть грань
feature-remove-face = Удалить грань
feature-thicken = Утолщение
feature-face-copy = Копия грани
feature-offset-surface = Смещение поверхности
feature-surface-replace = Заменить грань
feature-patch = Заплатка
feature-stitch = Сшивка
feature-trim = Обрезка поверхности
feature-split-face = Разделить грани
feature-split-body = Разделить тело
feature-mirror = Зеркало
feature-linear-array = Линейный массив
feature-circular-array = Круговой массив
feature-body-boolean = Булева тел
feature-move = Перенос
feature-piece = Кусок детали
feature-mirror-part = Зеркальная деталь
feature-instance = Копия детали
feature-comp-pattern = Массив компонентов
feature-import = Импорт
feature-mesh-piece = Сетка из файла
feature-mesh-solid = Тело из сетки
feature-mesh-recognised = Распознанная сетка

# Отказы документа.
value-not-clearable = Это значение нельзя оставить пустым: элементу оно нужно. Введите значение.
world-no-place = У этого элемента нет места в пространстве, поэтому его нельзя показать или измерить в окне вида.

## qymcad-ops — имена шагов отмены, по одному на запрос

# Эскиз
op-sketch-replace-seat = Перенести эскиз «{ $name }» на другую плоскость
op-sketch-set-origin = Переместить эскиз «{ $name }» по плоскости
op-sketch-note = Поставить заметку
op-sketch-make-driving = Сделать размер управляющим
op-sketch-make-driven = Сделать размер справочным
op-sketch-cut-at-crossing = Разрезать две кривые в точке пересечения
op-sketch-power-trim = Обрезать вдоль пути
op-sketch-corner-size = Изменить размер угла
op-sketch-scale = Масштабировать кривые
op-sketch-pattern-delete = Удалить массив кривых
op-sketch-projection-release = Отвязать проекцию
op-sketch-projection-remove = Удалить проекцию
op-sketch-projections-lay = Уложить спроецированные рёбра
op-sketch-figure-size = Изменить размер фигуры
op-sketch-accept-found = Принять плоскость, найденную для эскиза «{ $name }»
op-sketch-reference-point = Поставить опорную точку
op-sketch-switch-dimension = Переключить размер
op-sketch-move-note = Переместить заметку
op-sketch-node-tangent = Изменить касательную в узле сплайна
op-sketch-stitch = Сшить близкие точки
op-sketch-move-to-component = Перенести эскиз «{ $name }» в другой компонент

# Сборка
op-new-part = Новая деталь
op-new-assembly = Новая сборка
op-clone-component = Дублировать «{ $name }»
op-show-component = Показать «{ $name }»
op-hide-component = Скрыть «{ $name }»
op-show-in-context = Показать «{ $name }» в контексте
op-hide-in-context = Скрыть «{ $name }» в контексте
op-refused-not-around = Показать или скрыть вокруг детали в контексте можно только деталь той же сборки
op-show-all-components = Показать все компоненты
op-hide-all-components = Скрыть все компоненты
op-change-joint = Изменить сопряжение «{ $name }»
op-change-connector = Изменить опору «{ $name }»
op-delete-connector = Удалить опору «{ $name }»
op-change-mate = Изменить связь «{ $name }»
op-change-relation = Изменить отношение «{ $name }»
op-change-comp-pattern = Изменить массив «{ $name }»
op-delete-comp-pattern = Удалить массив «{ $name }»
op-add-external-ref = Сослаться из «{ $name }» на другую деталь
op-remove-external-ref = Удалить ссылку «{ $name }»

# Операции ленты
op-change-node = Изменить «{ $name }»
op-move-body = Перенести тело
op-delete-body = Удалить тело «{ $name }»
op-accept-found-by-place = Принять ссылки, найденные для «{ $name }»
op-set-body-look = Изменить вид тела
op-reorder-node = Переставить «{ $name }»
op-set-fill = Изменить области «{ $name }»

# Значения и параметры
op-add-param = Новый параметр «{ $name }»
op-rename-name = Переименовать «{ $from }» в «{ $to }»
op-set-named-value = Изменить «{ $name }»
op-set-value = Изменить значение
op-name-value = Назвать значение «{ $name }»
op-unname-value = Убрать имя «{ $name }»
op-clear-named-value = Очистить «{ $name }»
op-clear-value = Очистить значение

# Документ
op-set-meta = Изменить свойства проекта
op-set-units = Единицы: { $units }
op-date-created = Датировать документ
op-free-contour-offset = Сместить контур
op-free-contour-mirror = Отразить контур
op-free-contour-row = Расставить контур в ряд
op-free-contour-combine = Объединить два контура
op-free-contour-move = Переместить контур
op-free-contour-turn = Повернуть контур
op-free-contour-scale = Масштабировать контур
op-free-contour-delete = Удалить контуры
units-millimetre = Миллиметры
units-inch = Дюймы

# Файлы, буфер обмена и пачки шагов
op-land-import = Импортировать «{ $file }»
op-land-drawing = Импортировать чертёж «{ $file }»
op-rescale-import = Изменить масштаб «{ $file }»
op-remove-source = Убрать файл «{ $file }»
op-graft-part = Вставить изделие из библиотеки
op-paste-components = { $count ->
    [one] Вставить { $count } компонент
    [few] Вставить { $count } компонента
   *[many] Вставить { $count } компонентов
}
op-move-components = { $count ->
    [one] Перенести сюда { $count } компонент
    [few] Перенести сюда { $count } компонента
   *[many] Перенести сюда { $count } компонентов
}
op-paste-sketch = Вставить эскиз
op-paste-feature = Вставить операцию
op-paste-geometry = { $count ->
    [one] Вставить { $count } кривую
    [few] Вставить { $count } кривые
   *[many] Вставить { $count } кривых
}
op-move-geometry = { $count ->
    [one] Перенести сюда { $count } кривую
    [few] Перенести сюда { $count } кривые
   *[many] Перенести сюда { $count } кривых
}
op-batch = Несколько шагов
op-batch-steps = { $steps }

## qymcad-ops — подписи чисел операции

f-step-x = Шаг X
f-step-y = Шаг Y
f-step-z = Шаг Z
f-step-along = Шаг вдоль ребра
f-step2-x = Шаг 2 X
f-step2-y = Шаг 2 Y
f-step2-z = Шаг 2 Z
f-step2-along = Шаг 2 вдоль ребра
f-step3-x = Шаг 3 X
f-step3-y = Шаг 3 Y
f-step3-z = Шаг 3 Z
f-step3-along = Шаг 3 вдоль ребра
f-scale = Масштаб
f-move-x = Сдвиг X
f-move-y = Сдвиг Y
f-move-z = Сдвиг Z
f-turn-x = Поворот вокруг X
f-turn-y = Поворот вокруг Y
f-turn-z = Поворот вокруг Z
th-starts = Заходы
part-at-x = Положение X
part-at-y = Положение Y
part-at-z = Положение Z
part-dir-x = Направление X
part-dir-y = Направление Y
part-dir-z = Направление Z

## qymcad-ops — отказы эскиза

sketch-shape-no-size = У фигуры нет размера: её точки совпали или легли на одну прямую. Разведите точки и повторите.
sketch-pattern-no-direction = Выбранный элемент не задаёт направление ряда массива. Укажите прямую линию эскиза, которую не построил массив.
sketch-pattern-no-path = Выбранные кривые не складываются в один путь. Укажите кривые, соединённые концами, не построенные массивом.
sketch-pattern-too-large = { $count ->
    [one] Массив из { $count } экземпляра больше, чем строит программа. Уменьшите количество.
   *[other] Массив из { $count } экземпляров больше, чем строит программа. Уменьшите количество.
}
sketch-mirror-no-axis = Выбранный элемент не даёт линии, относительно которой отражать. Укажите прямую линию или ось.
sketch-corner-not-two-curves = Здесь нет угла: в одной точке должны кончаться две кривые. Укажите две кривые, которые сходятся концами.
sketch-corner-straight-joint = Кривые стыкуются по одной прямой: скруглять или срезать нечего.
sketch-corner-straight-passed = { $count ->
    [one] { $count } стык прямой и пропущен: угла там нет.
    [few] { $count } стыка прямые и пропущены: угла там нет.
   *[many] { $count } стыков прямые и пропущены: угла там нет.
}
sketch-corner-does-not-fit = Скругление или фаска не помещается в угол, поэтому ни один угол не изменён. Уменьшите значение.
sketch-not-a-corner = Эта кривая не скругление и не фаска угла, поэтому размера угла у неё нет.
sketch-figure-size-kind = Этот размер относится к фигуре другого типа.
sketch-no-crossing = Кривые не пересекаются.
sketch-extend-meets-nothing = Удлинённая кривая ни с чем не встречается. Начертите кривую, до которой её тянуть, или выберите другой конец.
sketch-extend-end-joined = Этот конец соединён с другой кривой: удлинение разорвало бы стык. Выберите свободный конец.
sketch-break-at-end = Разрыв на конце кривой ничего не режет. Укажите точку внутри кривой.
sketch-frame-point = Начало координат и оси эскиза нельзя переносить или удалять.
sketch-nothing-chosen = Ничего не выбрано. Выберите кривые или точки, с которыми работать.
sketch-constraint-redundant = Это в эскизе уже выполнено: связь ничего не добавит.
sk-place-held = Связи эскиза держат это в другом месте. Снимите связь, которая держит, или наберите другое место.
sketch-constraint-conflicts = Связь противоречит связям и размерам, которые уже есть в эскизе. Удалите одну из них, измените значение или сделайте размер справочным.
sketch-constraint-measures = Это размер, а не связь. Добавьте его инструментом «Размер».
sketch-dimension-edge-no-curve = Ребро не даёт одной кривой в плоскости эскиза, поэтому измерять нечего. Укажите ребро, которое лежит в плоскости или проецируется на неё одной кривой.
sketch-dimension-measures-nothing = Эта связь ничего не измеряет и не может быть размером.
sketch-not-a-dimension = Эта связь не размер.
sketch-reference-no-place = У кривой нет такого места. Укажите середину отрезка или дуги либо четверть, до которой доходит кривая.
sketch-reference-held = Там уже стоит точка. Используйте эту точку.
sketch-dimension-no-switch = Этот размер так переключить нельзя.
sketch-not-a-spline-node = Эта точка не узел сплайна.
sketch-move-same-component = Эскиз уже в этом компоненте.
sketch-move-on-face = Эскиз на грани тела остаётся в компоненте этого тела.
free-contour-gone = Контура больше нет в документе.
free-contour-broken = Кривые контура не смыкаются. Удалите контур и нарисуйте его заново.
free-contour-not-closed = Контур разомкнут. Выберите замкнутый контур.
free-contour-combine-itself = Выберите два разных контура.
sketch-constraint-same-point = Связь не может привязать точку к самой себе. Укажите две разные точки.
sketch-text-empty = Текст пуст. Введите хотя бы одну букву.
sketch-note-empty = Заметка пуста. Введите хотя бы одну букву.
sketch-too-few-points = Нужны хотя бы две точки.
sketch-seat-face-of-own-part = Эта грань принадлежит детали самого эскиза, а не другой детали.
sketch-seat-face-of-other-part = Эта грань принадлежит другой детали. Укажите её как грань другой детали, чтобы эскиз держал ссылку на неё.
sketch-seat-plane-of-other-part = Эта опорная плоскость принадлежит другой детали. Укажите плоскость детали самого эскиза или грань другой детали.
sketch-projections-nothing-to-lay = Укладывать нечего: у каждого спроецированного ребра уже есть кривая, или для них ещё ничего не построено.
sketch-scale-factor = Коэффициент масштаба должен быть больше нуля.
sketch-rebind-unknown = В эскизе нет названного здесь элемента. Выберите его заново.
sketch-circle-touches-two = Окружности, касающейся кривых, нужны ровно две кривые. Выберите две.
sketch-arc-not-at-end = Дуга должна начинаться на конце кривой. Укажите конец линии или дуги.
sketch-value-not-reached = Эскиз не может дойти до этого значения: геометрия поддаётся раньше. Попробуйте значение ближе к нынешнему или уберите связь, которая держит геометрию.
sketch-does-not-solve = Эскиз не решается так, как задано. Отмените последнее изменение или уберите связь или размер, который держит геометрию.
name-empty = Имя пустое. Введите имя.
name-taken-here = Имя { $name } здесь уже занято. Введите другое имя.

## qymcad-ops — отказы операций детали

array-step-zero = Шаг равен нулю, и все копии встали бы в одно место. Задайте шаг.
array-of-one = Массив из одного экземпляра — это само тело. Задайте количество от двух.
pattern-too-large = { $asked ->
    [one] Массив из { $asked } экземпляра превышает предел { $limit }. Уменьшите количество.
   *[other] Массив из { $asked } экземпляров превышает предел { $limit }. Уменьшите количество.
}
feature-same-body-twice = Одно и то же тело выбрано дважды. Выберите другое тело.
feature-source-not-part = Источником должна быть деталь.
feature-source-own-part = Деталь не может брать тело у самой себя. Выберите другую деталь.
piece-of-own-part = Это тело уже принадлежит этой детали. Выберите тело другой детали.
feature-needs-part = Операция работает в детали. Откройте деталь или создайте её.
feature-body-of-other-part = Операция читает тело другой детали. Деталь строится только на своих телах: выберите тело этой детали.
feature-record-held = Этот элемент уже занят другой операцией.
feature-change-other-kind = Изменение относится к операции другого типа, чем эта.
feature-no-profile = Не выбрано ни одной области. Щёлкните замкнутый контур эскиза.
fill-not-profiled = Эта операция не берёт областей.
fill-empty = Не выбрано ни одной области. Выберите хотя бы одну.
split-body-needs-two-pieces = Разделение оставляет тело целым. Поставьте плоскость или грань так, чтобы она пересекала тело.
stitch-needs-two-sheets = Для сшивки нужны хотя бы две поверхности. Выберите ещё одну поверхность.
revolve-axis-square-to-plane = Ось перпендикулярна плоскости эскиза, и профиль поворачивался бы в своей же плоскости. Укажите ось, лежащую в плоскости эскиза.
sweep-path-in-profile-sketch = Траектория лежит в эскизе профиля. Начертите траекторию в другом эскизе, поперёк профиля.
loft-needs-two-sections = Лофту нужно хотя бы два сечения.
loft-sections-share-sketch = Два сечения лежат в одном эскизе. Каждое сечение лофта должно быть из своего эскиза.
torus-tube-not-under-ring = Радиус трубы должен быть меньше радиуса кольца.
delete-piece-alone = Это собственное тело операции. Удалите операцию.
delete-piece-last = Это последний оставшийся кусок. Удалите операцию.
accept-name-not-held = В операции нет названной здесь ссылки. Выберите её заново.
datum-axis-direction-zero = Направление нулевое. Задайте хотя бы одно из X, Y и Z.
datum-axis-points-same = Оси нужны две разные точки.
datum-assembly-on-body = В сборке вспомогательный элемент строится на грани, ребре или вершине её детали, от базовой плоскости, другого вспомогательного элемента или по значениям. Выберите одно из них.
datum-assembly-part-elsewhere = Грань, ребро или вершина принадлежит детали вне этой сборки. Выберите элемент детали, вставленной в неё.
datum-placed-from-itself = Датум не может опираться на самого себя. Выберите другую опору.
rebuild-face-off-profile = Грань не лежит в плоскости остальных областей профиля. Укажите грань в этой плоскости.
rebuild-sketch-off-profile = Области { $sketch } не лежат в плоскости остальных областей профиля. Укажите области в этой плоскости.
profile-region-off-plane = Область не лежит в плоскости остальных областей профиля. Укажите область в этой плоскости.
rebuild-face-no-outline = Контур грани не замыкается в область. Укажите другую грань.
rebuild-face-not-flat = Грань не плоская. Укажите плоскую грань.
hole-recess-not-wider = Выемка { $recess } не шире отверстия { $hole }. Сделайте выемку шире отверстия.
thread-pitch-too-small = Шаг { $pitch } слишком мал.
thread-too-many-turns = { $turns ->
    [one] { $turns } виток — слишком много: не больше { $limit }. Увеличьте шаг или укоротите резьбу.
    [few] { $turns } витка — слишком много: не больше { $limit }. Увеличьте шаг или укоротите резьбу.
   *[many] { $turns } витков — слишком много: не больше { $limit }. Увеличьте шаг или укоротите резьбу.
}
auger-flight-not-under-pitch = Лента толщиной { $thickness } не помещается в шаг { $pitch }. Сделайте ленту тоньше шага.
helix-run-outs-past-length = Сбеги вместе ({ $ends }) длиннее резьбы ({ $length }). Укоротите сбеги или удлините резьбу.

## qymcad-ops — отказы сборки

connector-anchor-outside-owner = Опора поставлена на геометрию вне своего компонента. Укажите геометрию самого компонента.
connector-axis-no-direction = Точка не даёт направления. Для оси опоры укажите ребро, ось или грань.
joint-connector-taken = Эта опора уже принадлежит другому сопряжению. Выберите другое место.
joint-outside-active-assembly = Этот компонент вне сборки, которая правится. Откройте сборку, в которой стоят оба компонента, или выберите компонент внутри этой.
joint-one-connector = Обе стороны сопряжения — одна и та же опора. Укажите вторую.
joint-same-part = Обе стороны на одном компоненте. Укажите второй компонент.
joint-owner-inside-other = Один компонент стоит внутри другого. Сопрягайте компоненты, которые стоят рядом.
joint-same-subassembly = Оба компонента внутри одной подсборки. Откройте эту подсборку и сопрягите их там.
joint-as-built-not-finite = В расстановке как стоит есть число, которое не является конечным. Сдвиньте компоненты и повторите.
mate-change-other-kind = Связь не может сменить свой тип. Удалите её и создайте новую.
width-mate-not-distinct = Две стенки и деталь между ними должны быть тремя разными местами.
tangent-mate-needs-faces = Связи «Касание» нужны грани. Укажите по грани каждого компонента.
relation-same-slot = Обе стороны отношения — одно и то же движение. Укажите второе.
relation-needs-one-joint = Это отношение связывает два движения одного сопряжения. Укажите оба на одном сопряжении.
relation-needs-two-joints = Это отношение связывает движения двух сопряжений. Укажите второе на другом сопряжении.
relation-slot-not-free = У жёсткого сопряжения нет движения, которое можно связать. Укажите сопряжение, которое движется.
relation-needs-turn = Это движение не вращение. Укажите сопряжение, которое вращается.
relation-needs-travel = Это движение не ход. Укажите сопряжение, которое скользит.
comp-pattern-source-fixed = Источник массива нельзя сменить. Удалите массив и создайте новый.
comp-pattern-too-many = { $count ->
    [one] Массив из { $count } экземпляра превышает предел { $limit }. Уменьшите количество.
   *[other] Массив из { $count } экземпляров превышает предел { $limit }. Уменьшите количество.
}
external-ref-own-part = Грань принадлежит самой детали: ссылаться не на что.
external-ref-own-sketch = Эскиз принадлежит самой детали: ссылаться не на что.
external-ref-exists = Такая ссылка уже есть.
external-ref-face-not-known = Место грани, на которую ссылка, неизвестно: деталь, на которой она лежит, не построена. Перестройте деталь и повторите.
external-ref-sketch-not-known = Место эскиза, на который ссылка, неизвестно: компонент, в котором он лежит, не построен. Перестройте его и повторите.
external-ref-edge-not-known = Место ребра, на которое ссылка, неизвестно: деталь, на которой оно лежит, не построена. Перестройте деталь и повторите.
component-placement-not-finite = В размещении есть число, которое не является конечным. Введите положение заново.
component-clone-part-only = Дублируется только деталь. Выберите деталь, а не сборку.
component-already-there = Компонент уже есть в этой сборке.
component-after-itself = Компонент нельзя поставить после самого себя.
component-not-sibling = Два компонента стоят в разных сборках. Выберите компонент той же сборки.
group-too-few = Чтобы собрать группу, выберите хотя бы два компонента.
group-parents-differ = Компоненты стоят в разных сборках. Выберите компоненты одной сборки.
pull-nothing-moved = Ничего не сдвинуто.
pull-component-twice = Один и тот же компонент сдвигается дважды за одно перетаскивание.
mirror-source-no-body = Отражать нечего: в нём нет детали с телом. Укажите деталь или подсборку, в которой она есть.
mirror-plane-not-finite = В плоскости зеркала есть число, которое не является конечным. Укажите плоскость заново.

## qymcad-ops — отказы файлов, буфера обмена и пачек шагов

land-drawing-no-sketch = Чертёж не размещён: эскиз для него не создан.
land-drawing-empty = В чертеже нет ни одной кривой.
land-drawing-curve-not-finite = В кривой чертежа есть число, которое не является конечным. Файл повреждён.
land-rescale-reads-nothing = Этот файл в модели ничто не читает, масштабировать нечего.
land-import-empty = Файл ничего не приносит.
land-import-tree-broken = Строение файла не сходится: деталь называет родителя или повторяемую деталь, которой в нём нет.
land-import-solid-missing = Названного тела в файле нет.
paste-feature-not-on-face = Операцию сюда вставить нельзя. Выберите грань, на которую её поставить, и вставьте.
paste-components-none = В буфере обмена нет компонента.
paste-cut-into-itself = Вырезанные компоненты нельзя вставить в них самих. Выберите другую сборку.
paste-geometry-empty = Вставлять нечего: не выбрано ни одной кривой.
paste-geometry-not-finite = В месте вставки есть число, которое не является конечным. Вставьте снова.
paste-geometry-loose = Скопированная кривая называет точку, которая не скопирована. Копируйте кривые вместе с их концами.
paste-sketch-not-made = Эскиз для вставки создать не удалось.
clip-nothing-picked = Для копирования ничего не выбрано.
batch-empty = Выполнять нечего: шагов нет.
batch-made-step-not-before = Шаг читает значение, которое создаёт более поздний шаг.
batch-made-record-missing = Шаг называет точку или кривую, которую не создал ни один шаг до него.

## qymcad-rebuild — что называет ссылка в сообщении о ней

rebuild-what-anchor = Место опоры
rebuild-what-axis-edge = Ребро оси
rebuild-what-axis-face = Грань оси
rebuild-what-axis-vertex = Вершина оси
rebuild-vertex = Вершина
rebuild-what-plane-face = Грань плоскости
rebuild-what-point-vertex = Вершина точки
rebuild-what-projected-edges = Спроецированные рёбра
rebuild-what-projected-face = Спроецированная грань
rebuild-what-reference = Ссылка
rebuild-what-sketch-face = Грань эскиза
rebuild-what-fillet-edges = Рёбра скругления
rebuild-what-fillet-vertex = Вершина скругления
rebuild-what-fillet-face = Опорная грань скругления
rebuild-what-chamfer-edges = Рёбра фаски
rebuild-what-chamfer-face = Опорная грань фаски
rebuild-what-shell-faces = Грани оболочки
rebuild-what-draft-faces = Грани уклона
rebuild-what-draft-neutral = Нейтральная плоскость
rebuild-what-hole-face = Грань отверстия
rebuild-what-rim = Ребро кромки
rebuild-what-push-face = Сдвигаемая грань
rebuild-what-removed-faces = Удаляемые грани
rebuild-what-thicken-face = Утолщаемая грань
rebuild-what-up-to-face = Грань, до которой выдавливать
rebuild-what-path-edges = Рёбра траектории
rebuild-what-cut-face = Грань секущей плоскости
rebuild-what-copied-faces = Копируемые грани
rebuild-what-offset-faces = Смещаемые грани
rebuild-what-replaced-faces = Заменяемые грани
rebuild-what-patch-edges = Рёбра заплатки

## qymcad-rebuild — перестроение и его отказы

rebuild-found-by-place = Ссылка этой операции найдена не по имени, а по положению. Проверьте, та ли грань или то ли ребро взяты, и примите в свойствах или выберите заново.
rebuild-rebuilt-otherwise = Тело { $body } этой операции теперь получается иначе, чем сохранено в файле: объём { $now } мм³, в файле — { $saved } мм³. Проверьте операцию и то, на чём она стоит.
rebuild-saved-body-gone = В файле сохранено тело { $body } этой операции ({ $saved } мм³), а операция его больше не создаёт. Проверьте операцию и то, на чём она стоит.
rebuild-body-not-saved = Операция теперь создаёт тело { $body } ({ $now } мм³), которого в файле нет. Проверьте операцию и то, на чём она стоит.
rebuild-cache-nothing-derived = Построенной модели для хранения ещё нет.
rebuild-cache-unwritten = Построенную модель не удалось сохранить рядом с проектом. Следующее открытие перестроит её, это дольше.
rebuild-cache-unreadable = Построенная модель, сохранённая рядом с проектом, не читается. Она перестраивается.
rebuild-cache-version = Построенная модель рядом с проектом записана другой версией ({ $got }). Она перестраивается.
rebuild-cache-other-document = Построенная модель рядом с проектом относится к другому документу. Она перестраивается.
rebuild-cache-body-broken = Тело построенной модели рядом с проектом повреждено. Она перестраивается.
rebuild-body-key-too-large = Операцию { $node } нельзя построить: её номер слишком велик. Сохраните проект и сообщите о проблеме.
rebuild-input-gone = Того, что читает эта операция ({ $id }), больше нет в документе. Откройте операцию и выберите это заново.
rebuild-input-other-part = Операция читает тело другой детали (операция { $node }). Деталь строится только на своих телах: выберите тело этой детали.
rebuild-no-part-body = У детали здесь ещё нет тела, с которым работала бы эта операция. Начните с операции, которая создаёт тело.
rebuild-input-not-built = Тело, которое читает эта операция, не построено (операция { $node }). Сначала почините ту операцию.
rebuild-not-repeatable = Массив не может повторить операцию { $node }: она не строит тела. Укажите операции, которые строят тело: отверстие, вырез, бобышку.
rebuild-part-has-no-body = У детали, которую повторяет эта копия, нет тела (деталь { $part }). Сначала почините ту деталь.
rebuild-datum-not-placed = Датум, который читает эта операция, не удалось поставить ({ $datum }). Сначала почините этот датум.
rebuild-part-not-placed = Деталь, с которой проецируется ребро ({ $part }), не стоит в этой сборке: { $why }
rebuild-edge-not-round = Ребро не окружность. Укажите круглое ребро.
rebuild-chord-at-vertices = Скругление по хорде не принимает радиусы в вершинах. Скруглите по радиусу или уберите радиусы в вершинах.
rebuild-legs-with-law = Скругление с двумя катетами кладёт каждый катет одной длины вдоль всех рёбер: радиусы в вершинах, в точках и у рёбер, хорда, полное скругление и часть ребра с ним не сочетаются. Скруглите с равными катетами или уберите их.
# A fillet refusal: radii of edges with a chord or radii at vertices.
rebuild-edge-radii-mixed = Скругление, рёбрам которого заданы свои радиусы, не принимает хорду и радиусы в вершинах и точках. Снимите «Радиус у каждого ребра» или скруглите по радиусу и уберите радиусы в вершинах и точках.
# A refusal of a fillet whose span of each edge ends where it starts or before it.
rebuild-span-backwards = Участок каждого ребра скругления кончается там же, где начинается, или раньше: поставьте конец дальше начала.
# A refusal of a partial fillet whose edge is given a span of its own twice.
rebuild-edge-span-twice = Ребру скругления свой участок задан дважды: оставьте один.
# A fillet refusal: one edge given a radius of its own twice.
rebuild-edge-radius-twice = Одному ребру скругления свой радиус задан дважды. Задайте ему один радиус.
rebuild-edge-size-twice = Одно ребро фаски входит в два набора со своим размером. Оставьте его в одном наборе.
rebuild-edge-turned-twice = Одно ребро фаски перевёрнуто дважды. Переверните его один раз.
rebuild-edge-set-off-edges = Ребро со своим размером не входит в рёбра операции. Выберите его в операцию или снимите его размер.
rebuild-point-off-edges = Точка скругления стоит на ребре, которое оно не скругляет. Выберите это ребро в скругление или уберите точку.
rebuild-points-at-one-share = Две точки скругления стоят в одном месте ребра. Сдвиньте одну из них или уберите её.
rebuild-face-not-round = Грань не даёт оси: это не цилиндр, не конус, не сфера и не тор. Укажите круглую грань.
rebuild-axis-points-meet = Две точки оси стоят в одном месте. Укажите две разные точки.
rebuild-contour-not-region = Выбранный контур ({ $contour }) при нынешних кривых не ограничивает области. Замкните контур или выберите другой.
rebuild-contour-not-chain = Кривые контура ({ $contour }) не идут конец к концу. Соедините их концы.
rebuild-curve-unreadable = У кривой эскиза ({ $curve }) не хватает точки или нет размера. Удалите её или начертите заново.
rebuild-no-lone-points = В эскизе нет отдельной точки, где поставить отверстие. Начертите точку в эскизе.
rebuild-no-contour = Операция не берёт контура. Выберите замкнутый контур эскиза.
rebuild-sketch-not-placed = Плоскость эскиза ({ $sketch }) не удалось поставить. Откройте эскиз и укажите его плоскость заново.
rebuild-import-not-read = Импортированный файл ({ $source }) не прочитан. Перестройте модель.
rebuild-import-format = Импортированный файл ({ $source }) не того формата, что хранит точные тела. Импортируйте его как сетку.
rebuild-solid-not-in-file = { $solids ->
    [one] В файле { $solids } тело, и тела { $solid } среди них нет. Импортируйте файл заново.
    [few] В файле { $solids } тела, и тела { $solid } среди них нет. Импортируйте файл заново.
   *[many] В файле { $solids } тел, и тела { $solid } среди них нет. Импортируйте файл заново.
}
rebuild-mesh-piece-unread = Сетку импортированного файла ({ $source }) прочитать не удалось. Импортируйте файл заново.
rebuild-pattern-too-large = { $asked ->
    [one] Массив из { $asked } экземпляра больше, чем строит программа. Уменьшите количество.
   *[other] Массив из { $asked } экземпляров больше, чем строит программа. Уменьшите количество.
}
rebuild-parcel-lost = Часть перестроения, шедшая в фоне, потерялась. Она построится заново при следующем перестроении.
rebuild-anchor-not-placed = Опору не удалось поставить на её геометрию ({ $connector }). Откройте опору и укажите её место заново.
rebuild-mate-not-solvable = Эта связь не может держаться между названными ею поверхностями ({ $mate }). Укажите другие грани.
rebuild-foreign-face-unheld = Эскиз ({ $sketch }) стоит на грани другой детали, а ссылка на эту грань удалена. Укажите плоскость эскиза заново.
rebuild-foreign-edge-unheld = Ось { $node } идёт по ребру другой детали, а ссылка на это ребро удалена. Укажите ось заново.
rebuild-foreign-face-read-unheld = { $node } читает грань другой детали, а ссылка на эту грань удалена. Укажите грань заново.
rebuild-foreign-face-read-unplaced = { $node } читает грань другой детали, а положение одной из двух деталей неизвестно.
rebuild-foreign-body-unheld = { $node } берёт инструментом тело другой детали, а ссылка на это тело удалена. Укажите тело заново.
rebuild-foreign-body-unplaced = { $node } берёт инструментом тело другой детали, а положение одной из двух деталей неизвестно. Расставьте обе детали и перестройте.
rebuild-foreign-sketch-unheld = { $node } строится по эскизу другой детали, а ссылка на этот эскиз удалена. Укажите эскиз заново.
rebuild-foreign-sketch-unplaced = { $node } строится по эскизу другой детали, а положение одной из двух деталей неизвестно или взяты эскизы двух других деталей. Разместите обе детали или возьмите эскизы одной детали.
rebuild-foreign-edge-unplaced = Ось { $node } идёт по ребру другой детали, чьё место в сборке ещё неизвестно. Расставьте обе детали и перестройте.
rebuild-sketch-face-gone = Грани, на которой стоит эскиз ({ $sketch }), больше нет: создавшая её операция удалена. Укажите эскизу новую плоскость.

## qymcad-notice — что сказать, когда перестроение кончилось

rebuild-panicked = Перестроение остановилось на внутренней ошибке. Модель показана такой, какой была. Сохраните проект и сообщите о проблеме.
rebuild-not-run = Перестроение не выполнено: { $why }
rebuild-node-failed = Операция не построена: { $why }
rebuild-nodes-failed = { $count ->
    [one] Не построена { $count } операция. Почему — сказано у красной в ленте.
    [few] Не построены { $count } операции. Почему — сказано у красных в ленте.
   *[many] Не построено { $count } операций. Почему — сказано у красных в ленте.
}
rebuild-found-by-place-count = { $count ->
    [one] { $count } ссылка найдена по положению, а не по имени. Проверьте результат.
    [few] { $count } ссылки найдены по положению, а не по имени. Проверьте результат.
   *[many] { $count } ссылок найдено по положению, а не по имени. Проверьте результат.
}
# A fault: a grounded part lies inside a sub-assembly a joint moves; $part is its name.
asm-grounded-inside-moving = { $part } закреплена, но лежит внутри подсборки, которую двигает соединение: относительно соседей она стоит, а вместе с подсборкой едет. Чтобы она стояла в мире, закрепите саму подсборку.
# Said when the rebuild of an edit stopped on an internal fault and the edit was taken back.
session-rebuild-failed-undone = Перестроение остановилось на внутренней ошибке, «{ $what }» убрано. Вернуть можно через «Повторить»; сохраните проект и сообщите о проблеме.

## qymcad-session — задания, файлы и буфер обмена

session-op-done = Готово: { $what }
session-undone = Отменено: { $what }
session-redone = Повторено: { $what }
session-sketch-undo-floor = В истории эскиза раньше шагов нет. Чтобы отменить шаги до него, завершите эскиз
session-context-left = Подсборки, которая правилась, больше нет. Правка продолжается в сборке уровнем выше.
session-context-left-part = Детали, которая правилась, больше нет. Правка продолжается в сборке уровнем выше.
session-context-gone = Этого компонента в документе больше нет.
session-context-not-here = Этот компонент стоит не прямо в сборке, которая правится. Сначала откройте сборку, в которой он стоит.
session-context-at-root = Верхняя сборка уже открыта: выходить некуда.
session-sketch-edited = Редактировать эскиз
session-clip-node = Операция скопирована
session-clip-geometry = { $count ->
    [one] Скопирована { $count } кривая
    [few] Скопированы { $count } кривые
   *[many] Скопировано { $count } кривых
}
session-clip-geometry-cut = { $count ->
    [one] Вырезана { $count } кривая
    [few] Вырезаны { $count } кривые
   *[many] Вырезано { $count } кривых
}
session-exported = Записано в { $file }: { $count ->
    [one] { $count } тело или кривая
    [few] { $count } тела или кривые
   *[many] { $count } тел или кривых
}
session-export-left-out = { $count ->
    [one] { $count } тело не записано в { $file }: у сетки нет точной формы. Экспортируйте его в формат сетки.
    [few] { $count } тела не записаны в { $file }: у сетки нет точной формы. Экспортируйте их в формат сетки.
   *[many] { $count } тел не записано в { $file }: у сетки нет точной формы. Экспортируйте их в формат сетки.
}
session-export-nothing = В этом формате записывать нечего: нет ни видимого тела, ни тела с точной формой, ни кривой.
session-drawing-written = { $format } -> { $file }
session-recovery-looking = Поиск несохранённой работы…
session-recovery-discarding = Несохранённая работа отбрасывается…
session-autosave-removing = Удаление автосохранения…
session-file-not-imported = Файлы { $format } не импортируются: проект открывается через Файл -> Открыть проект…, а изделие вставляется из Библиотеки изделий.
session-file-not-exported = Выбранное нельзя записать в { $format }. Выберите другой формат.
session-file-named-taken = Файл { $path } уже есть. Чтобы записать поверх, выберите его по полному имени или наберите другое имя.
session-pending-nothing = Ни один импорт не ждёт ответа.
session-pending-other-answer = Ответ не подходит к вопросу импорта. Ответьте на заданный вопрос.
session-import-running = Чтение файла…
session-drawing-definitions-only = Чертёж ничего не размещает, а только определяет блоки, поэтому показаны сами блоки.
session-classify-running = Подсчёт поверхностей сетки…
session-part-saving = Сохранение детали в библиотеку…
session-part-reading = Чтение изделия из библиотеки…
session-part-saved = Деталь «{ $title }» сохранена в библиотеку
session-trial-running = Расчёт превью…

## qymcad-io — отказы файлов

io-not-this-format = Файл не является файлом { $format }. Проверьте, что расширение соответствует содержимому.
io-not-read-here = Файл { $format } здесь не читается. Откройте его командой для файлов этого типа.
io-not-written-here = Файл { $format } здесь не записывается. Воспользуйтесь командой для файлов этого типа.
io-truncated = Файл { $format } кончается раньше, чем обещает: он обрезан. Возьмите целую копию файла.
io-broken = Файл { $format } содержит не то, что требует его формат ({ $at }). Файл повреждён.
io-not-finite = В файле { $format } есть число, которое не является конечным ({ $at }). Файл повреждён.
io-index-out-of-range = Файл { $format } ссылается на элемент, которого в нём нет ({ $at }). Файл повреждён.
io-too-deep = Файл { $format } вложен глубже { $limit } уровней. Такой глубокий файл программа не читает.
io-too-many = В файле больше { $what }, чем берёт программа: не больше { $limit }.
io-empty = В файле { $format } нечего рисовать.
io-unknown-unit = Файл { $format } называет единицу, которой программа не знает: «{ $word }».
io-side-file-outside = Нужный ему файл «{ $name }» лежит вне его папки и поэтому не читается. Положите его рядом с файлом.
io-side-file-missing = Нужный ему файл «{ $name }» рядом не найден. Положите его в ту же папку и откройте файл снова.
io-mesh-refused = Сетка файла не взята: { $why }
io-tree-broken = Строение модели не сходится на элементе { $node }: { $why }
io-document-refused = Проект не прочитан: { $why }
io-empty-over-full = { $count ->
    [one] В файле на диске есть работа ({ $count } запись), и поверх неё записался бы пустой документ. Ничего не записано.
    [few] В файле на диске есть работа ({ $count } записи), и поверх неё записался бы пустой документ. Ничего не записано.
   *[many] В файле на диске есть работа ({ $count } записей), и поверх неё записался бы пустой документ. Ничего не записано.
}
io-disk = Диск отказал: { $why }
io-schema-refused = Проект не открыт: { $why }
upgrade-newer = Файл создан более новой версией программы (формат файла { $schema }; эта версия читает форматы до { $current }). Откройте его в той версии или обновите программу.
upgrade-older = В файле указан формат { $schema }, более ранний, чем писала любая выпущенная версия программы (самый ранний читаемый — { $earliest }). Файл повреждён или создан другой программой.
upgrade-not-text = Проект формата { $schema } повреждён: его документ не является текстом.
upgrade-unreadable = Проект формата { $schema } не прочитан: { $detail }
upgrade-broken = Проект формата { $schema } повреждён: запись { $record } ссылается на то, чего в нём нет.
upgrade-brought = Проект сохранён прежней версией программы (формат файла { $from }) и приведён к формату { $to }. При сохранении он будет записан в новом формате.
upgrade-brought-left-out = Проект сохранён прежней версией программы (формат файла { $from }) и приведён к формату { $to }. Часть сохранённого не имеет места в этой версии и не перенесена: { $left }.
upgrade-left-body-name = имена тел: { $count }
upgrade-left-body-without-step = тела из сетки без шага, который их строит: { $count }
upgrade-left-step-without-body = шаги, читающие удалённое тело, элемент построения или деталь: { $count }
upgrade-left-step-without-profile = шаги, чьи контуры эскиза удалены: { $count }
upgrade-left-dimension = размеры эскиза нулевой величины или вне допустимого: { $count }
upgrade-left-formula = формулы, которые эта версия не читает (их числа сохранены): { $count }
upgrade-left-formula-without-place = формулы чисел, которым теперь нет места: { $count }
upgrade-left-value-name = имена значений, которых нет или которые уже заняты: { $count }
upgrade-left-param-name = параметры, чьё имя не может читать формула: { $count }
upgrade-left-point-at-vertex = точки построения на вершине, оставлены на месте: { $count }
upgrade-left-projection-without-body = проекции удалённого тела, их кривые сохранены: { $count }
upgrade-left-projection-of-later-body = проекции тела, построенного после их эскиза, их кривые сохранены: { $count }
upgrade-left-pattern-without-source = массивы эскиза, чьи исходные кривые удалены, их копии сохранены: { $count }
upgrade-left-sketch-without-face = эскизы на удалённой грани, положены на XY: { $count }
upgrade-left-placed-mark = отметки ссылок, найденных по месту: { $count }
upgrade-left-assembly-record = соединители, соединения, сопряжения и ссылки на удалённое: { $count }
io-spot-whole = файл целиком
io-spot-element-at = { $kind } { $number }, байт { $offset }
io-spot-item-at = элемент { $item } в «{ $kind } { $number }», байт { $offset }
io-spot-element-on-line = { $kind } в строке { $line }
io-spot-named = { $kind } «{ $name }»
io-spot-line = строка { $line }
io-spot-byte = байт { $offset }
io-spot-element = { $kind } { $number }
io-spot-entry = запись «{ $name }»
io-element-vertex = вершина
io-element-transform = преобразование
io-element-model-part = часть модели
io-element-triangle = треугольник
io-element-accessor = аксессор
io-element-node = узел
io-element-buffer = буфер
io-element-object = объект
io-element-component = компонент
io-element-constellation = созвездие
io-element-header = заголовок
io-element-curve = кривая
io-count-pieces = кусков и размещений
io-count-triangles = треугольников
io-count-curves = кривых
io-count-bytes = байт в одной записи
io-tree-parent-not-before = его родитель стоит не раньше него
io-tree-repeat-not-a-piece = повторяемый им элемент стоит не раньше него или не несёт формы
io-tree-colours-mismatched = у него цветов: { $colours }, а треугольников: { $triangles }

## qymcad-kernel-port, qymcad-occt — геометрическая библиотека

# A refusal of the kernel: the operation that refused, then why.
kernel-refused-in = { $op }: { $why }
kernel-op-process-start = Запуск программы
kernel-op-exchange-read = Чтение файла
kernel-op-exchange-write = Запись файла
kernel-hole-wider-than-face = Отверстие { $diameter } шире грани ({ $face }). Уменьшите отверстие.
kernel-auger-outer-not-above-shaft = Наружный диаметр { $outer } не больше вала ({ $shaft }). Увеличьте наружный диаметр.
kernel-thread-not-of-face = Резьба { $nominal } не подходит к грани { $face }. Выберите размер по грани или грань по размеру.
kernel-thread-too-deep = Глубина витка { $depth } мм не меньше радиуса { $radius } мм: для Ø{ $dia } шаг { $pitch } слишком крупный
kernel-thread-longer-than-face = Резьба длиной { $length } мм длиннее цилиндра ({ $face } мм). Укоротите резьбу
kernel-built-without-exceptions = Этот выпуск программы не умеет перехватить сбой операции моделирования, и одна неудачная форма закрыла бы его с несохранённой работой. Установите официальный выпуск QymCAD.

## qymcad-scene — почему элемент не показан

scene-hidden-gone = Не показан: его больше нет в модели.
scene-hidden-not-built = Не показан: он ещё не построен, или его операция не удалась.
scene-hidden-empty = Не показан: тело пустое.
scene-hidden-consumed = Не показан: это тело поглотила более поздняя операция.
scene-hidden-suppressed = Не показан: его операция подавлена.
scene-hidden-past-bar = Не показан: его операция стоит ниже линии отката.
scene-hidden-edited-away = Не показан, пока правится операция, из которой он построен.
scene-hidden-component-hidden = Не показан: скрыт компонент, в котором он стоит.
scene-hidden-outside-context = Не показан: он вне компонента, который правится.
scene-hidden-while-sketching = Не показан, пока открыт эскиз.
scene-hidden-by-hand = Скрыт. Чтобы показать, поставьте его галочку в дереве.
scene-hidden-used-by-operation = Скрыт: по нему сделана операция. Чтобы показать, поставьте его галочку в дереве.
scene-hidden-outlines-off = Не показан: эскизы выключены в 3D-виде.
scene-hidden-cut-away = Не показан: сечение отрезает его целиком.
scene-hidden-no-place = У него нет места в пространстве, где его показать.

## qymcad-select — что уходит из выбора

select-dropped-gone = Выбранного элемента больше нет в модели, он снят с выбора.
select-dropped-not-built = Выбранный элемент не построен (его операция подавлена или ниже линии отката) и снят с выбора.
select-dropped-split = Выбранный элемент разделился на куски и снят с выбора. Выберите нужный кусок.
select-dropped-merged = Выбранная грань слилась с соседней и снята с выбора.
select-dropped-rejoined = Выбранный кусок разрезанной грани снова цел и снят с выбора.
select-dropped-unnamed = Выбранный элемент больше не находится в модели и снят с выбора.
select-left-by-tool = { $count ->
    [one] { $count } выбранный элемент не подходит к этому инструменту и не взят.
    [few] { $count } выбранных элемента не подходят к этому инструменту и не взяты.
   *[many] { $count } выбранных элементов не подходят к этому инструменту и не взяты.
}

## qymcad-threads

threads-no-service-started = Программе не удалось запустить одну из своих фоновых задач. Закройте другие программы, чтобы освободить память, и запустите QymCAD снова.

## qymcad — окно программы

app-name = QymCAD
commands-search = Поиск команды
file-filter = Файлы { $name }
recovery-title = Найдена несохранённая работа
recovery-offer = Найдена работа, не сохранённая в сеансе, который закончился неожиданно: { $path }. Откройте её, чтобы продолжить, или отбросьте.
recovery-open = Открыть
recovery-discard = Отбросить

## qymcad-doc - faults of a document, refusals of its structure and values, and of a project file

# A fault of a document, listed when a project file or a change would break it.
fault-id-mismatch = Элемент хранится под чужим номером.
fault-id-twice = Два элемента делят один номер.
fault-dangling = Элемент ссылается на другой элемент, которого нет в документе.
fault-elsewhere-in-sketch = Элемент эскиза ссылается на элемент другого эскиза.
fault-dimension-mismatch = Связь и её значение не сходятся: у размера нет значения или значение есть у связи, которая не размер.
fault-figure-frame = Кривой каркаса фигуры нет среди кривых этой фигуры.
fault-spline-too-short = У сплайна { $found ->
    [one] { $found } узел
    [few] { $found } узла
    [many] { $found } узлов
   *[other] { $found } узла
}, а нужно не меньше двух.
fault-offset-dimension = Размер, задающий эквидистанту, не является расстоянием между кривыми.
fault-contour-loop = Контур через окружающие его контуры оказывается внутри самого себя.
fault-free-contour-broken = Кривые свободного контура не сходятся в контур.
fault-holder-nodes = Эскиз, вспомогательный элемент или массив компонентов должен принадлежать ровно одной операции ленты. Операций, которым он принадлежит: { $found }.
fault-timeline-order = Порядок ленты не перечисляет каждую операцию ровно один раз.
fault-reads-later = Элемент читает другой элемент, который стоит в ленте позже.
fault-body-in-assembly = Операция, которая создаёт или меняет тело, принадлежит сборке, а у сборки нет своих тел.
fault-name-misfiled = { $count ->
    [one] { $count } имя грани или ребра записано
    [few] { $count } имени граней или рёбер записаны
    [many] { $count } имён граней или рёбер записаны
   *[other] { $count } имени граней или рёбер записаны
} под неверным номером.
fault-absorption-dangling = Таблица имён граней и рёбер записывает слияние имён, которых в ней нет: { $count ->
    [one] { $count } имя
    [few] { $count } имени
    [many] { $count } имён
   *[other] { $count } имени
}.
fault-name-unknown = Ссылка содержит имена граней или рёбер, которых документ не знает: { $count ->
    [one] { $count } имя
    [few] { $count } имени
    [many] { $count } имён
   *[other] { $count } имени
}.
fault-query-too-deep = Ссылка вложена слишком глубоко: глубина { $depth }, а программа читает не больше { $limit }.
fault-not-finite = Сохранённое число не является конечным.
fault-param-name-twice = У двух параметров одно и то же имя.
fault-limits-crossed = Нижний предел движения сопряжения стоит выше верхнего.
fault-palette-unsound = Цвета треугольников детали называют цвет, которого нет в её палитре, или палитра слишком велика.
fault-root-count = В документе одна верхняя сборка, а в этом их { $found }.
fault-root-not-assembly = Верхний компонент — деталь, а не сборка.
fault-parent-loop = Компонент через окружающие его компоненты оказывается внутри самого себя.
fault-tree-too-deep = Компоненты вложены на { $found } уровней; документ допускает не больше 256.
fault-parent-not-assembly = Компонент стоит в детали. Компоненты стоят только в сборках.
fault-of-joint-use = Опора, созданная для одного сопряжения или одной связи «Ширина», должна использоваться ровно одним из них. Сопряжений и связей, которые её используют: { $found }.
fault-joint-same-connector = Сопряжение соединяет опору саму с собой.
fault-group-too-few = В связи «Группа» { $found ->
    [one] { $found } компонент
    [few] { $found } разных компонента
    [many] { $found } разных компонентов
   *[other] { $found } разных компонента
}, а нужно не меньше двух.
fault-width-not-distinct = Две стенки и деталь между ними в связи «Ширина» не являются тремя разными опорами.
fault-relation-slots-same = Отношение связывает движение само с собой.
fault-relation-joints = Отношение связывает движения одного сопряжения там, где его вид связывает два сопряжения, или наоборот.
fault-pattern-parent = Исходный компонент или копия массива компонентов стоит не в сборке этого массива.
fault-pattern-source = Исходный компонент массива — не деталь или верхняя сборка.
fault-pattern-copies = Копии массива компонентов повторяются или включают исходный компонент.
fault-pattern-count = В массиве компонентов { $found ->
    [one] { $found } копия
    [few] { $found } копии
    [many] { $found } копий
   *[other] { $found } копии
}, а по его количеству нужно { $expected }.
fault-external-own-source = Ссылка на другую деталь читает геометрию той детали, которой принадлежит сама ссылка.

# Why a project file was not read.
file-not-finite = В файле проекта есть число, которое не является конечным: { $at }. Файл повреждён.
file-value-out-of-range = В файле проекта есть значение вне допустимого: { $at }: { $limit }. Файл повреждён.
file-too-deep = Файл проекта вложен слишком глубоко в { $at }: программа читает глубину не больше { $limit }.
file-broken = Файл проекта не сходится: { $count ->
    [one] найдена { $count } ошибка
    [few] найдены { $count } ошибки
    [many] найдено { $count } ошибок
   *[other] найдено { $count } ошибки
}. Файл повреждён.
file-unreadable = Файл не является проектом этой программы или повреждён: { $detail }

# A change refused because the document after it would not hang together.
refused-would-break-document = Изменение не сделано: оно сломало бы документ ({ $count ->
    [one] { $count } ошибка
    [few] { $count } ошибки
    [many] { $count } ошибок
   *[other] { $count } ошибки
}). Сохраните проект и сообщите о проблеме.

# A fault of the program found while a change is made.
edit-id-taken = Элемент добавлен под номером { $id }, который уже занят другим элементом. Ничего не изменено. Сохраните проект и сообщите о проблеме.

# The step name of undo when a component is saved to the library as a document of its own.
op-save-subtree = Сохранить компонент в библиотеку

# A reference whose geometry was not found, picked with no place to tell.
ref-not-found = { $what }: геометрия не найдена. Выберите её заново.
# A reference that matched several elements where it names one.
ref-many-found = { $what }: вместо одного найдено элементов: { $count }. Выберите заново.
# A reference whose geometry was not found, with where it stood when it was picked.
ref-lost-was-at = { $what }: геометрия не найдена. При выборе она стояла в точке X { $x }, Y { $y }, Z { $z }. Выберите её заново.

# Refusals of the structure of the document.
structure-cycle = Компонент нельзя перенести в него самого или в компонент внутри него. Укажите другую сборку.
structure-part-target = В детали нет компонентов. Укажите сборку.
structure-root = Верхнюю сборку нельзя переместить или удалить.
structure-in-use = { $count ->
    [one] Этот элемент использует { $count } другой элемент.
    [few] Этот элемент используют { $count } других элемента.
    [many] Этот элемент используют { $count } других элементов.
   *[other] Этот элемент используют { $count } других элемента.
} Удалите его вместе с зависимыми или сначала уберите эти использования.
structure-order-breaks-inputs = При таком порядке операция встала бы раньше того, что она читает. Укажите другое место.
structure-gone = Этого элемента больше нет в документе.

# Refusals of the table of names of faces and edges: faults of the program.
topo-name-collision = Двум граням или рёбрам дано одно имя, и ссылка на них стала бы неоднозначной. Сохраните проект и сообщите о проблеме.
topo-name-misfiled = Имя грани или ребра записано под неверным номером. Сохраните проект и сообщите о проблеме.

# Refusals of values and parameters.
value-gone = Этого значения больше нет в документе: его элемент удалён.
value-limits-crossed = Нижний предел { $min } стоит выше верхнего предела { $max }. Задайте нижний предел меньше верхнего.
value-drive-outside-limits = Значение лежит вне пределов этого движения, от { $min } до { $max }. Введите значение внутри них или измените пределы.
value-name-taken = Имя «{ $name }» уже дано другому значению. Выберите другое имя.
value-name-without-value = У «{ $name }» нет значения. Задайте значение или используйте другое имя.
value-param-keeps-name = Параметр «{ $name }» не может лишиться имени: имя и есть параметр. Удалите параметр.
value-reads-itself = Формула возвращается к самой себе: { $chain }. Запишите её через другие имена.

# Why an item has no place in space.
world-item-gone = Этого элемента больше нет в документе, поэтому у него нет места в пространстве.
world-no-owner = Этот элемент не принадлежит ни одной операции ленты, поэтому у него нет места в пространстве.
world-parent-loop = Компоненты вокруг этого элемента стоят друг в друге по кругу, поэтому у него нет места в пространстве. Документ повреждён.

## qymcad-value - refusals of a formula, a name and a range

# A formula typed in a value field.
error-expr-bad-number = «{ $what }» — не число
error-expr-comma = Запятая здесь не отделяет ни дробную часть, ни аргументы функции: пишите 1.5 или 1,5
error-expr-unit-of-other-quantity = «{ $what }» не подходит к этой величине: длина — в mm, cm, m или in, угол — в deg

# A name typed for a value or a parameter.
ident-empty = имя пустое: введите имя
ident-bad-start = имя не может начинаться с «{ $found }»: начните его с буквы
ident-bad-char = в имени не может быть «{ $found }»: используйте буквы, цифры и _

# A number outside the range of its field.
value-below-min = значение должно быть не меньше { $min }
value-above-max = значение должно быть не больше { $max }

## qymcad-math - how a calculation ended

# A system of equations with no answer: a fault of the program, not of the model.
math-linalg-not-positive-definite = Расчёт не дал ответа: у уравнений нет единственного решения. Сообщите о проблеме.
math-linalg-not-finite = Расчёт не дал ответа: входное число не является конечным. Сообщите о проблеме.
math-linalg-singular = Расчёт не дал ответа: уравнения слишком тесно зависят друг от друга. Сообщите о проблеме.
math-linalg-mismatched = Расчёт не дал ответа: таблица чисел { $first-rows } x { $first-columns } не подходит к таблице { $second-rows } x { $second-columns }. Сообщите о проблеме.

# An iterative calculation: how it ended.
math-lm-converged = Расчёт сошёлся.
math-lm-steps-spent = Расчёт исчерпал все шаги и не сошёлся. Результат — ближайший из достигнутых.
math-lm-out-of-time = У расчёта вышло время. Результат — ближайший из достигнутых.
math-lm-not-finite = Расчёт встретил число, которое не является конечным, и остановился. Сообщите о проблеме.
math-lm-mismatched = Расчёт остановился: ожидалось чисел { $first-rows } x { $first-columns }, а дано { $second-rows } x { $second-columns }. Сообщите о проблеме.

## qymcad-solver - what the assembly and the sketch come to when they are solved

# The verdict of the assembly.
assembly-held = Все сопряжения выполнены.
assembly-not-held = Не все сопряжения выполнены: компоненты расходятся на { $residual }. Они остаются там, где стояли. Найдите сопряжения или связи, которые противоречат друг другу.
assembly-stuck = Сборку не удалось решить: расчёт пришёл к числам, которые не являются конечными. Компоненты остаются там, где стояли.

# What became of a component dragged with the pointer.
assembly-pull-moved = Компонент сдвинут.
assembly-pull-held = Сопряжения держат компонент на месте: никакое свободное движение не приближает его.
assembly-pull-grounded = Компонент закреплён на месте. Освободите его, чтобы перетащить.
assembly-pull-unknown-body = Перетаскиваемого компонента нет в решаемой сборке.

# What of the assembly is left out of the solve; the rest is solved.
assembly-refused-unknown-body = Сопряжение или связь «Ширина» называет компонент, которого нет в сборке. Оно не учитывается.
assembly-refused-one-body = Все стороны сопряжения или связи «Ширина» лежат на одном компоненте. Оно не учитывается. Укажите второй компонент.
assembly-refused-not-of-slot = Сопряжению задано значение или предел для движения, которого у его вида нет. Значение не учитывается.
assembly-refused-loose-relation = Отношение называет сопряжение, которое не решается, или движение, которого у сопряжения нет. Отношение не учитывается.
assembly-refused-duplicate-body = Один компонент задан дважды. Второй не учитывается.

# The verdict of the sketch.
sketch-solved = Все связи выполнены.
sketch-not-solved = Не все связи выполнены: геометрия расходится на { $residual }. Уберите связь или размер, который противоречит остальным.
sketch-out-of-time = У эскиза вышло время: { $count ->
    [one] { $count } его часть не решена
    [few] { $count } его части не решены
    [many] { $count } его частей не решены
   *[other] { $count } его части не решены
} до конца. Геометрия — ближайшая из достигнутых.

# Why a part of the sketch has no answer; it is left as it stood.
sketch-part-not-finite = Часть эскиза пришла к числам, которые не являются конечными, и оставлена как была.
sketch-part-radius-not-positive = Радиус получился нулевым или отрицательным, и эта часть эскиза оставлена как была. Измените размер или связь, которая его уменьшает.
sketch-part-unwound = Часть эскиза не удалось решить, она оставлена как была. Остальной эскиз решён.

# What of the sketch is left out of the solve.
sketch-refused-unknown-point = Связь называет точку, которой нет в эскизе. Связь не учитывается.
sketch-refused-no-radius = Связи нужен радиус окружности, у которой его нет. Связь не учитывается.
sketch-refused-unreadable-spline = Связь называет сплайн, у которого меньше двух узлов. Связь не учитывается.
sketch-refused-duplicate-point = Одна точка задана дважды. Вторая не учитывается.
sketch-refused-duplicate-radius = Радиус одной окружности задан дважды. Второй не учитывается.
sketch-refused-radius-without-point = У радиуса нет точки центра в эскизе. Он оставлен как есть.
sketch-refused-point-not-finite = Координаты точки не являются конечными числами. Точка не учитывается вместе со всеми связями на ней.

## qymcad-curve2 - refusals of contours, regions, splines, offsets and text

# A chain of curves that should close into a contour.
curve-contour-no-edges = В контуре нет кривых.
curve-contour-not-finite = Кривая { $edge } контура содержит число, которое не является конечным, или не имеет размера.
curve-contour-whole-among-others = Кривая { $edge } замкнута сама на себя, и у неё нет концов, чтобы соединиться с другими кривыми контура. Сделайте её отдельным контуром.
curve-contour-gap = Конец кривой { $edge } стоит в { $gap } от начала следующей. Соедините их концы.
curve-contour-not-closed = Область у кривой { $edge } не замыкается там, где сходятся кривые. Сдвиньте кривые, сходящиеся там, или нарисуйте их заново.

# A curve left out when the regions of a sketch are found.
curve-region-curve-not-finite = Кривая содержит число, которое не является конечным, или не имеет размера, и не входит в области.
curve-region-curve-out-of-range = Кривая лежит слишком далеко от начала координат и не входит в области. Перенесите её ближе к началу координат.
curve-region-curve-too-small = Кривая так мала, что сводится к точке, и не входит в области.

# A spline that cannot be made.
curve-spline-too-few-poles = Сплайну нужно не меньше четырёх управляющих точек, а у этого их { $poles }.
curve-spline-knot-count = У сплайна { $knots ->
    [one] { $knots } узел параметра
    [few] { $knots } узла параметра
    [many] { $knots } узлов параметра
   *[other] { $knots } узла параметра
}, а их должно быть на четыре больше, чем управляющих точек. Сплайн повреждён.
curve-spline-not-finite = Узел параметра или управляющая точка сплайна не является конечным числом. Сплайн повреждён.
curve-spline-knots-decrease = Узел параметра { $at } сплайна меньше предыдущего. Сплайн повреждён.
curve-spline-unclamped = Сплайн не начинается и не заканчивается в своих крайних управляющих точках. Сплайн повреждён.
curve-spline-knot-repeated = Внутренний узел параметра { $at } сплайна повторяется четыре раза или больше, и кривая разорвалась бы в этом месте. Сплайн повреждён.
curve-spline-too-few-nodes = Сплайну через узлы нужно не меньше двух узлов, а у этого их { $nodes }.
curve-spline-not-closed = Сплайн должен быть замкнутым, но не возвращается к своему началу.
curve-spline-empty-piece = Запрошенный кусок сплайна лежит вне него или не имеет длины.
curve-spline-no-fit = Через эти точки не проходит единственный сплайн. Разведите точки, которые лежат друг на друге.

# Points joined where they fall together.
curve-weld-bad-cell = Расстояние { $cell }, на котором точки сливаются, не является размером больше нуля. Сообщите о проблеме.
curve-weld-not-finite = Точка содержит число, которое не является конечным.
curve-weld-out-of-range = Точка лежит дальше { $limit } от начала координат. Перенесите её ближе к началу координат.

# An offset of a curve that cannot be laid.
offset-past-radius = Эквидистанта доходит до радиуса { $radius }: с этой стороны от кривой ничего не остаётся. Задайте расстояние меньше радиуса.
offset-collapses-to-nothing = От эквидистанты ничего не остаётся: расстояние больше, чем позволяет кривая. Уменьшите расстояние.
offset-not-finite = Кривая или расстояние не является конечным числом. Введите расстояние заново.

# A text that cannot be outlined.
text-font-unreadable = Шрифт не прочитан: файл не является шрифтом или в нём нет этого начертания. Выберите другой шрифт.
text-missing-glyph = В шрифте нет знака для «{ $character }». Выберите другой шрифт или уберите этот знак.

## qymcad-mesh - refusals of meshes, subdivision cages, cylinders on a mesh and of filling an outline with triangles

# A mesh that cannot be taken.
mesh-too-many-vertices = В сетке больше вершин, чем держит программа ({ $count }).
mesh-too-many-triangles = В сетке больше треугольников, чем держит программа ({ $count }).
mesh-vertex-not-finite = Вершина { $vertex } сетки содержит число, которое не является конечным. Сетка повреждена.
mesh-vertex-too-far = Вершина { $vertex } сетки лежит слишком далеко от начала координат. Сетка повреждена или сдвинута слишком далеко.
mesh-corner-out-of-range = Треугольник { $triangle } сетки называет вершину { $corner }, а в сетке { $vertices ->
    [one] { $vertices } вершина
    [few] { $vertices } вершины
    [many] { $vertices } вершин
   *[other] { $vertices } вершины
}. Сетка повреждена.
mesh-normals-mismatched = В сетке { $normals ->
    [one] { $normals } нормаль
    [few] { $normals } нормали
    [many] { $normals } нормалей
   *[other] { $normals } нормали
} на { $vertices ->
    [one] { $vertices } вершину
    [few] { $vertices } вершины
    [many] { $vertices } вершин
   *[other] { $vertices } вершины
}. Сетка повреждена.
mesh-triangle-out-of-range = Грань сетки называет треугольник { $triangle }, а в сетке { $triangles ->
    [one] { $triangles } треугольник
    [few] { $triangles } треугольника
    [many] { $triangles } треугольников
   *[other] { $triangles } треугольника
}. Сетка повреждена.
mesh-empty-face = В грани сетки нет ни одного треугольника. Сетка повреждена.
mesh-map-singular = Перемещение сплющивает сетку или содержит число, которое не является конечным. Проверьте масштаб и перемещение.

# A subdivision cage that cannot be taken.
mesh-cage-too-many-points = В разбитом каркасе больше точек, чем держит программа ({ $count }). Разбейте его меньшее число раз.
mesh-cage-point-not-finite = Точка { $point } каркаса содержит число, которое не является конечным.
mesh-cage-too-few-corners = У грани { $face } каркаса { $corners ->
    [one] { $corners } угол
    [few] { $corners } угла
    [many] { $corners } углов
   *[other] { $corners } угла
}, а грани нужно не меньше трёх.
mesh-cage-corner-out-of-range = Грань { $face } каркаса называет точку { $corner }, а в каркасе { $points ->
    [one] { $points } точка
    [few] { $points } точки
    [many] { $points } точек
   *[other] { $points } точки
}.

# A cylinder found on the triangles of a mesh.
mesh-cylinder-triangle-out-of-range = Грань называет треугольник { $triangle }, а в сетке { $triangles ->
    [one] { $triangles } треугольник
    [few] { $triangles } треугольника
    [many] { $triangles } треугольников
   *[other] { $triangles } треугольника
}.
mesh-cylinder-too-few-triangles = На цилиндре { $found ->
    [one] лежит только { $found } треугольник
    [few] лежат только { $found } треугольника
    [many] лежат только { $found } треугольников
   *[other] лежат только { $found } треугольника
}, а нужно не меньше трёх. Выберите круглую область побольше.
mesh-cylinder-on-the-axis = Треугольники лежат на самой оси, или у кромки нет радиуса. Выберите круглую область сетки.
mesh-cylinder-no-length = Треугольники лежат по обе стороны от кромки поровну, и направление вдоль оси не определить. Выберите область по одну сторону от кромки.

# An outline with holes filled with triangles; the outline or a hole is named first.
mesh-ring-outer = Внешний контур
mesh-ring-hole = Отверстие { $number }
mesh-triangulate-too-few-points = { $ring }: { $points ->
    [one] { $points } отдельная точка
    [few] { $points } отдельные точки
    [many] { $points } отдельных точек
   *[other] { $points } отдельной точки
}, а нужно не меньше трёх.
mesh-triangulate-not-finite = { $ring }: точка содержит число, которое не является конечным.
mesh-triangulate-no-area = { $ring }: точки лежат на одной прямой и не охватывают площади.
mesh-triangulate-hole-outside = Отверстие { $number } лежит не внутри внешнего контура.
mesh-triangulate-hole-not-bridged = Отверстие { $number } пересекает внешний контур или другое отверстие.
mesh-triangulate-crossing = Внешний контур или отверстие пересекает само себя или другое.

## qymcad-meshfit - recognising the surfaces of a mesh

meshfit-stopped = Работа с сеткой остановлена.
meshfit-nothing-left = Не осталось поверхности для распознавания: все треугольники сетки ({ $dropped }) не имеют площади или повторяют друг друга.

## qymcad-kernel-port - what the geometry kernel answers

# A fillet or chamfer refusal: every edge picked is a smooth joint of an earlier fillet.
kernel-all-edges-smooth = Все выбранные рёбра являются гладкими стыками прежних скруглений: скруглять и снимать фаску нечего. Выберите острые рёбра.
# A revolve refusal: the axis does not lie in the plane of the profile.
kernel-axis-across-profile-plane = Ось вращения не лежит в плоскости профиля. Выберите ось в плоскости эскиза.
# A fillet or chamfer refusal; $scope is kernel-scope-every-edge or kernel-scope-these-edges.
kernel-blend-not-built = При этом размере не удаётся скруглить рёбра или снять фаску { $scope }: { $why }{ $named ->
        [0] { "" }
        [one] , у одного ребра
       *[other] , у рёбер: { $named }
    }. { $builds }
# Part of kernel-blend-not-built: the largest share of the size asked that builds.
kernel-blend-builds-at = Строится при { $percent } % заданного размера: уменьшите размер или выберите меньше рёбер.
# Part of kernel-blend-not-built: no smaller size was found that builds.
kernel-blend-builds-smaller = Уменьшите размер или выберите меньше рёбер.
kernel-blend-stage-unsaid = ядро не назвало причину
kernel-blend-stage-no-start = грани не вмещают скругление такого размера
kernel-blend-stage-walk-stopped = скругление оборвалось вдоль ребра
kernel-blend-stage-twisted = поверхность скругления вышла скрученной
kernel-blend-stage-corner = скругления не сходятся в вершине, где встречаются
kernel-blend-stage-not-sound = получившееся тело не цельное
kernel-blend-stage-over-ceiling = получившееся тело держит грани с зазором больше, чем допускает исходное тело
kernel-blend-stage-crossing = скругления соседних рёбер пересекают друг друга
kernel-blend-stage-face-eaten = скругления сходятся на грани, которую съедают целиком, и не оставляют целостного тела
# A fillet or chamfer fault: the result stands past the body it was made from.
kernel-blend-past-body = Тело после скругления вышло на { $beyond } за пределы исходного тела, такой результат негоден. Попробуйте другой размер или скруглите меньше рёбер за раз.
# A fillet or chamfer fault: an edge lies on the seam of a round face.
kernel-blend-seam-stuck = Ребро лежит на шве круглой грани, и скругление или фаска на нём не строятся. Выберите рёбра меньшими группами или измените размер.
# A fillet or chamfer fault: the result has an impossible volume, in mm^3.
kernel-blend-volume-wrong = Тело после скругления вышло с невозможным объёмом ({ $before } -> { $after } мм³). Попробуйте другой размер или скруглите меньше рёбер за раз.
# A fillet or chamfer refusal: the body has no edges at all.
kernel-body-has-no-edges = У тела нет рёбер для скругления или фаски.
# An operation fault: a body it reads is not built; $input is one of kernel-input-*.
kernel-body-not-held = Не построено тело, нужное этой операции: { $input }. Исправьте операцию, которая его строит.
# An operation fault: the result is not a sound solid.
kernel-broken-solid = Результат не является целостным телом, и исправить его не удалось. Попробуйте другой размер или поставьте операцию раньше соседних скруглений и фасок.
# A chamfer refusal: the leg is larger than a face beside the edge.
kernel-chamfer-too-big = { $named ->
        [0] Катет фаски { $leg } больше грани рядом с ребром
        [one] Катет фаски { $leg } больше грани рядом с одним ребром
       *[other] Катет фаски { $leg } больше грани рядом с рёбрами: { $named }
    }: { $takes }.
kernel-chamfer-takes-up-to = наибольший катет, при котором фаска строится, — { $leg }. Уменьшите катет
kernel-chamfer-takes-smaller = уменьшите катет
# A draft refusal: one face cannot be tilted from this neutral plane.
kernel-draft-face-cannot-tilt = Одну из граней нельзя наклонить на { $angle }° от этой нейтральной плоскости. Возьмите угол меньше или другую нейтральную грань.
# A draft refusal: the faces cannot be tilted at this angle.
kernel-draft-failed = Грани не наклоняются на { $angle }°. Чаще всего мешает тонкая стенка: поставьте уклон раньше оболочки или возьмите угол меньше.
# A refusal: none of the edges picked is on the body; $held is how many named edges the body has.
kernel-edges-not-found = { $asked ->
        [1] Выбранного ребра больше нет на теле
        [one] Ни одного из { $asked } выбранного ребра больше нет на теле
        [few] Ни одного из { $asked } выбранных рёбер больше нет на теле
        [many] Ни одного из { $asked } выбранных рёбер больше нет на теле
       *[other] Ни одного из { $asked } выбранных рёбер больше нет на теле
    }: операция выше по ленте изменила тело. { $held ->
        [0] Исправьте эту операцию, затем выберите рёбра заново.
       *[other] Выберите рёбра заново.
    }
# An operation refusal: it produced nothing.
kernel-empty-result = Операция ничего не построила. Проверьте её значения и тела, к которым она применяется.
# Отказ скругления: углы не встают на таком отступе от вершин.
kernel-corner-setback-not-built = Углы не встают на отступе { $setback }: ближе наибольшего радиуса или катета у угла или дальше ребра у угла они не помещаются. Задайте отступ больше наибольшего радиуса или катета и короче рёбер или снимите «Отступ на углах», или выберите Угол «Плоский».
# A chamfer refusal: the reference face borders none of the edges.
kernel-chamfer-reference-apart = Опорная грань не прилегает ни к одному ребру фаски. Выберите грань у ребра или снимите опорную грань.
# A chamfer refusal: the angle runs the bevel past the other face of an edge.
kernel-chamfer-angle-open = При угле { $angle } фаска не доходит до второй грани ребра. Задайте угол меньше { $most }.
kernel-full-round-not-found = Полному скруглению нужна плоская грань между двумя плоскими гранями, идущими вдоль неё в одну сторону, как верх ребра жёсткости: выберите среднюю грань такого ребра.
# A fillet refusal: the faces of an edge rounded by a chord meet smoothly along it.
kernel-chord-faces-tangent = Грани ребра сходятся гладко на его протяжении: скругление там не может быть шириной в хорду. Скруглите это ребро радиусом или исключите его.
kernel-chord-tilt-past-faces = Хорда повёрнута сильнее, чем позволяют грани ребра: один из её катетов лёг бы в пустоту. Уменьшите наклон.
# A fillet refusal: two radii given along one chain of tangent edges.
kernel-fillet-radii-along-one-chain = Рёбрам, которые плавно продолжают друг друга, заданы разные радиусы: такая цепочка скругляется одним радиусом. Задайте её рёбрам один радиус или скруглите их отдельными операциями.
# A chamfer refusal: two sizes given along one chain of tangent edges.
kernel-chamfer-sizes-along-one-chain = Рёбрам, которые плавно продолжают друг друга, заданы разные размеры фаски: такая цепочка снимается одним размером. Задайте её рёбрам один размер или снимите фаски отдельными операциями.
# A chamfer refusal: its bevels mitred at a corner were not built there.
kernel-chamfer-mitre-not-built = Угол «На ус» строится там, где сходящиеся в угол рёбра фаски прямые или дуги вокруг оси своих граней и идут все в одну сторону либо два в одну, а одно прямое в другую, и скос кончается на плоской грани. Выберите другой Угол или сделайте фаски этих рёбер по отдельности.
# Отказ: результат стал годным только после починки, оставившей зазоры больше допустимых.
kernel-tolerance-over-ceiling = Результат держится только с зазорами до { $tolerance } мкм, а допустимо не больше { $ceiling } мкм. Измените размер или постройте иначе.
kernel-body-too-loose = Рёбра тела расходятся до { $tolerance } мкм, а операция читает не больше { $ceiling } мкм. Почините тело или импортируйте его заново с меньшим допуском.
# An extrude refusal: the face it should reach up to is behind its start.
kernel-face-not-ahead = Грань, до которой должно идти выдавливание, не лежит впереди профиля. Выберите грань по направлению выдавливания или разверните направление.
# A refusal: none of the faces picked is on the body; $held is how many named faces the body has.
kernel-faces-not-found = { $asked ->
        [1] Выбранной грани больше нет на теле
        [one] Ни одной из { $asked } выбранной грани больше нет на теле
        [few] Ни одной из { $asked } выбранных граней больше нет на теле
        [many] Ни одной из { $asked } выбранных граней больше нет на теле
       *[other] Ни одной из { $asked } выбранных граней больше нет на теле
    }: операция выше по ленте изменила тело. { $held ->
        [0] Исправьте эту операцию, затем выберите грани заново.
       *[other] Выберите грани заново.
    }
# An operation fault inside the geometry library.
kernel-fault = Геометрия не построилась из-за внутренней ошибки. Сохраните проект и сообщите о проблеме.
# A refusal of every door: the geometry kernel did not start on this machine.
# An import refusal: the file is not there.
kernel-file-missing = Файл не найден: { $path }. Проверьте, что он ещё лежит в этой папке.
# An import refusal; $format is kernel-format-step or kernel-format-iges.
kernel-file-not-readable = Файл не читается как { $format }. Проверьте, что файл целый и действительно в этом формате.
# An import refusal: the file was read and holds no shape.
kernel-file-nothing-inside = В файле { $format } нет геометрии для импорта.
# A fillet refusal: each edge takes the radius alone, not together.
kernel-fillet-edges-one-by-one = Скругление { $radius } берётся на этих рёбрах только по одному: соседние скругления пересекаются. Уменьшите радиус или скруглите рёбра отдельными операциями.
# A fillet refusal; $takes is kernel-fillet-takes-up-to, -nothing or -no-radius, $smooth the smooth joints passed over.
kernel-fillet-radius-too-big = { $edges ->
        [one] Скругление { $radius } не берётся на { $edges } ребре
        [few] Скругление { $radius } не берётся на { $edges } рёбрах
        [many] Скругление { $radius } не берётся на { $edges } рёбрах
       *[other] Скругление { $radius } не берётся на { $edges } рёбрах
    }: { $takes }.{ $smooth ->
        [0] { "" }
        [one] { " " }Пропущен { $smooth } гладкий стык прежнего скругления.
        [few] { " " }Пропущено { $smooth } гладких стыка прежних скруглений.
        [many] { " " }Пропущено { $smooth } гладких стыков прежних скруглений.
       *[other] { " " }Пропущено гладких стыков прежних скруглений: { $smooth }.
    }
# Part of kernel-fillet-radius-too-big: the edges take no radius at all.
kernel-fillet-takes-nothing = они не берут ни одного радиуса: их концы упираются в гладкий стык прежнего скругления. Уберите эти рёбра из выбора или сначала скруглите соседние
kernel-fillet-takes-no-radius = ядро не строит у них ни одного радиуса, даже много меньше заданного. Уберите эти рёбра из выбора или скруглите их отдельным скруглением
# Part of kernel-fillet-radius-too-big: the largest radius the edges take.
kernel-fillet-takes-up-to = наибольший радиус, который они берут, { $radius }. Уменьшите радиус
# The name of a file format, in kernel-file-* and kernel-write-failed.
kernel-format-iges = IGES
# The name of a file format, in kernel-file-* and kernel-write-failed.
kernel-format-step = STEP
# A helical feature refusal; $stage is one of kernel-helix-stage-*.
kernel-helix-not-built = Винтовой элемент не построился: { $stage }. Измените шаг, глубину или профиль.
# A helical feature refusal: the profile reaches past the axis.
kernel-helix-profile-past-axis = Профиль заходит за ось: он глубже радиуса, в который врезается. Сделайте глубину меньше радиуса.
# Part of kernel-helix-not-built: the step that did not come out.
kernel-helix-stage-cap = торцевая грань не замкнулась
# Part of kernel-helix-not-built: the step that did not come out.
kernel-helix-stage-face = две соседние направляющие не образовали грань
# Part of kernel-helix-not-built: the step that did not come out.
kernel-helix-stage-pipe = профиль не удалось провести вдоль винтовой линии
# Part of kernel-helix-not-built: the step that did not come out.
kernel-helix-stage-profile = профиль не остался замкнутым контуром в начале винтовой линии
# Part of kernel-helix-not-built: the step that did not come out.
kernel-helix-stage-rail = не построилась направляющая винтовой поверхности
# Part of kernel-helix-not-built: the step that did not come out.
kernel-helix-stage-sew = грани не сшились в замкнутое тело
# A helical feature refusal: the helix is too short to build.
kernel-helix-too-short = Винтовая линия слишком коротка для построения. Увеличьте длину.
# Part of kernel-body-not-held: which body is missing.
kernel-input-asked = тело, о котором задан вопрос
# Part of kernel-body-not-held: which body is missing.
kernel-input-join = тело, к которому присоединяется пластина
# Part of kernel-body-not-held: which body is missing.
kernel-input-path-body = тело с рёбрами траектории
# Part of kernel-body-not-held: which body is missing.
kernel-input-sheet = лист для сшивки
# Part of kernel-body-not-held: which body is missing.
kernel-input-source = тело, к которому она применяется
# Part of kernel-body-not-held: which body is missing.
kernel-input-surface = поверхность, заменяющая грани
# Part of kernel-body-not-held: which body is missing.
kernel-input-tool = тело-инструмент
# A loft refusal: fewer than two sections are given.
kernel-loft-needs-two-sections = { $given ->
    [0] Лофту нужно не меньше двух сечений, а не выбрано ни одного. Выберите эскизы-сечения по порядку.
    [1] Лофту нужно не меньше двух сечений, а выбрано только одно. Выберите ещё один эскиз-сечение.
   *[other] Лофту нужно не меньше двух сечений, выбрано сечений: { $given }. Выберите эскизы-сечения заново.
}
# A loft refusal: no surface runs through the sections.
kernel-loft-not-built = Через эти сечения не удалось провести поверхность. Проверьте, что сечения замкнуты, идут по порядку и не перекручены друг относительно друга.
# A mesh recognition refusal; $stage is one of kernel-recognise-stage-*.
kernel-mesh-not-recognised = Сетку не удалось распознать в точные поверхности: { $stage }. Импортируйте её как есть, телом из плоских граней.
# A mesh refusal: the triangles do not sew into a closed body.
kernel-mesh-not-sewn = Сетку не удалось сшить в замкнутое тело: чаще всего в ней есть дыры или несвязанные треугольники. Исправьте сетку или импортируйте её как сетку.
# A mirror refusal: a hollow body mirrored about its own face and kept with its image.
kernel-mirror-of-hollow-body = Полое тело, отражённое по собственной грани и оставленное вместе с отражением, даёт лишние стенки внутри. Отразите тело до оболочки или выберите другую плоскость.
# Part of kernel-nothing-named: what was to be selected.
kernel-named-boundary-edges = рёбра границы
# Part of kernel-nothing-named: what was to be selected.
kernel-named-copies = положения копий
# Part of kernel-nothing-named: what was to be selected.
kernel-named-edges = рёбра
# Part of kernel-nothing-named: what was to be selected.
kernel-named-faces = грани
# Part of kernel-nothing-named: what was to be selected.
kernel-named-path-edges = рёбра траектории
# Part of kernel-nothing-named: what was to be selected.
kernel-named-sheets = листы для сшивки
# Part of kernel-nothing-named: what was to be selected.
kernel-named-sites = места отверстий
# An operation refusal: it needs a solid and the body is a surface.
kernel-needs-solid = Эта операция работает с телом, а здесь поверхность. Сначала придайте поверхности толщину.
# An operation refusal: it works on a body and there is none.
kernel-needs-source-body = Операция применяется к телу, а тела ещё нет. Сначала создайте тело.
# A profile operation refusal: there is no profile.
kernel-no-profile = Нет профиля, из которого строить. Выберите замкнутый контур эскиза.
# An operation refusal: a size is zero or below; $size is one of kernel-size-*.
kernel-not-above-zero = Значение должно быть больше нуля: { $size }.
# A display fault: the body could not be turned into triangles for the view.
kernel-not-tessellated = Тело не удалось подготовить к показу. Сохраните проект и сообщите о проблеме.
# A warning on a built fillet or chamfer: some edges were left out.
kernel-note-edges-dropped = { $dropped ->
    [one] { $dropped } из { $asked } рёбер не взялось и осталось острым, остальные сделаны. Откройте операцию двойным щелчком, чтобы выбрать другие рёбра или другой размер.
    [few] { $dropped } из { $asked } рёбер не взялись и остались острыми, остальные сделаны. Откройте операцию двойным щелчком, чтобы выбрать другие рёбра или другой размер.
    [many] { $dropped } из { $asked } рёбер не взялись и остались острыми, остальные сделаны. Откройте операцию двойным щелчком, чтобы выбрать другие рёбра или другой размер.
   *[other] { $dropped } из { $asked } рёбер не взялись и остались острыми, остальные сделаны. Откройте операцию двойным щелчком, чтобы выбрать другие рёбра или другой размер.
}
# A warning on an imported body; $why is the refusal that kept it from being cleaned.
kernel-note-kept-as-it-came = Импортированное тело не удалось привести в порядок, оно оставлено таким, каким пришло из файла. { $why }
# A warning on a built body: it was built a hair short of the size asked; $by is the share.
kernel-note-stepped-back = Размер точно не строится, поэтому тело построено чуть меньше (на одну часть из { $parts }). Проверьте результат.
# A warning on a built body: a rounding ran out to nothing at an end; $percent is the share of the end edge.
kernel-note-ran-out = Скругление не могло закончиться на своём радиусе и сходит на нет на отрезке до { $percent } % концевого ребра. Проверьте результат.
kernel-note-inner-rounding-sharp = Стенка тоньше скругления, которое она вбирает, и { $edges } { $edges ->
    [one] внутреннее ребро осталось острым
    [few] внутренних ребра остались острыми
   *[many] внутренних рёбер остались острыми
}: их скругление остатком радиуса не построилось. Сделайте стенку толще скругления или скруглите эти рёбра сами.
# A warning on a built body: a rounding asked to roll along its edges closed an end on no face there and was built
# keeping to the surface of its faces; $contours is how many of its contours.
kernel-note-kept-on-surface = Скругление по рёбрам не смогло замкнуть { $contours ->
    [one] { $contours } конец
    [few] { $contours } конца
   *[many] { $contours } концов
} на гранях там, и { $contours ->
    [one] этот контур построен
   *[other] эти контуры построены
} по поверхности граней за их рёбрами. Проверьте конец скругления; откройте его снова и примените, чтобы скругление выбрало само, или отметьте «Сохранять поверхность».
# An operation refusal: it was to add material and added none; volumes in mm^3.
kernel-nothing-added = Операция не добавила материала ({ $before } -> { $after } мм³). Проверьте значения операции и её положение относительно тела.
# An intersection refusal: the bodies share no volume.
kernel-nothing-in-common = У тел нет общего объёма: они стоят порознь или только касаются. Выберите другое тело или другой вид операции.
# A pattern of features refusal: what a feature changed of its body is not found.
kernel-feature-change-not-found = Не найдено, что элемент изменил на этом теле, поэтому его нельзя повторить. Сделайте массив всего тела.
# An operation refusal: nothing was selected for it; $what is one of kernel-named-*.
kernel-nothing-named = Для операции ничего не выбрано: { $what }. Выберите их и примените снова.
# An operation refusal: it was to remove material and removed none; volumes in mm^3.
kernel-nothing-removed = Операция не сняла материала ({ $before } -> { $after } мм³): инструмент не заходит в тело. Проверьте, где стоит инструмент и на какую глубину он идёт.
# An export refusal: the tree to write is empty.
kernel-nothing-to-write = Записывать нечего: в экспорте нет ни одного тела. Выберите тела для экспорта и повторите.
# A face offset refusal: a round face moved to or past its axis.
kernel-offset-past-radius = Круглая грань, смещённая к своей оси на радиус ({ $radius }) или больше, сходится на оси и выворачивается. Задайте расстояние меньше { $radius } или смещайте в другую сторону.
# The name of the operation a refusal was given for.
kernel-op-ask = Измерение модели
# The name of the operation a refusal was given for.
kernel-op-boolean = Булева операция с телами
# The name of the operation a refusal was given for.
kernel-op-chamfer = Снятие фаски
# The name of the operation a refusal was given for.
kernel-op-copy-faces = Копирование граней
# The name of the operation a refusal was given for.
kernel-op-draft = Уклон граней
# The name of the operation a refusal was given for.
kernel-op-fillet = Скругление рёбер
# The name of the operation a refusal was given for.
kernel-op-from-mesh = Построение тела из сетки
# The name of the operation a refusal was given for.
kernel-op-helical = Построение винтового элемента
# The name of the operation a refusal was given for.
kernel-op-hole = Сверление отверстий
# The name of the operation a refusal was given for.
kernel-op-land-import = Размещение импортированного тела
# The name of the operation a refusal was given for.
kernel-op-load-bodies = Загрузка геометрии
# The name of the operation a refusal was given for.
kernel-op-loft = Построение лофта
# The name of the operation a refusal was given for.
kernel-op-mirror = Зеркальное отражение тела
# The name of the operation a refusal was given for.
kernel-op-move = Перемещение тела
# The name of the operation a refusal was given for.
kernel-op-offset-faces = Смещение граней
# The name of the operation a refusal was given for.
kernel-op-patch = Построение заплатки
# The name of the operation a refusal was given for.
kernel-op-pattern = Построение массива
# The name of the operation a refusal was given for.
kernel-op-feature-pattern = Построение массива элементов
# The name of the operation a refusal was given for.
kernel-op-primitive = Построение примитива
# The name of the operation a refusal was given for.
kernel-op-prism = Выдавливание
# The name of the operation a refusal was given for.
kernel-op-push-face = Перемещение грани
# The name of the operation a refusal was given for.
kernel-op-recognise = Распознавание сетки
# The name of the operation a refusal was given for.
kernel-op-remove-faces = Удаление граней
# The name of the operation a refusal was given for.
kernel-op-replace-faces = Замена граней
# The name of the operation a refusal was given for.
kernel-op-revolve = Вращение
# The name of the operation a refusal was given for.
kernel-op-save-bodies = Сохранение геометрии
# The name of the operation a refusal was given for.
kernel-op-shell = Построение оболочки
# The name of the operation a refusal was given for.
kernel-op-split-body = Разделение тела
# The name of the operation a refusal was given for.
kernel-op-split-faces = Разделение граней
# The name of the operation a refusal was given for.
kernel-op-stitch = Сшивка листов
# The name of the operation a refusal was given for.
kernel-op-sweep = Протягивание
# The name of the operation a refusal was given for.
kernel-op-take-solid = Выделение одного тела из нескольких
# The name of the operation a refusal was given for.
kernel-op-tessellate = Подготовка к показу
# The name of the operation a refusal was given for.
kernel-op-thicken = Утолщение
# The name of the operation a refusal was given for.
kernel-op-trim = Обрезка
# A patch refusal: too few boundary edges are on the body to close the boundary.
kernel-patch-boundary-open = { $found ->
    [0] Ни одно из { $asked } рёбер границы не лежит на теле, а незамкнутая граница не ограничивает заплатку. Выберите рёбра замкнутой границы заново.
    [one] Только { $found } из { $asked } рёбер границы лежит на теле, а незамкнутая граница не ограничивает заплатку. Выберите рёбра замкнутой границы заново.
    [few] Только { $found } из { $asked } рёбер границы лежат на теле, а незамкнутая граница не ограничивает заплатку. Выберите рёбра замкнутой границы заново.
    [many] Только { $found } из { $asked } рёбер границы лежат на теле, а незамкнутая граница не ограничивает заплатку. Выберите рёбра замкнутой границы заново.
   *[other] Только { $found } из { $asked } рёбер границы лежат на теле, а незамкнутая граница не ограничивает заплатку. Выберите рёбра замкнутой границы заново.
}
# A patch refusal: no face spans these edges.
kernel-patch-not-built = На эти рёбра не натягивается поверхность. Выберите рёбра, образующие одну замкнутую границу.
# A sweep refusal; $fault is one of kernel-path-not-joined, kernel-path-no-start-direction, kernel-path-too-short.
kernel-path-broken = Траектория протягивания непригодна: { $fault }. Укажите траекторию заново.
# A sweep refusal: the edges of the path do not join into one chain.
kernel-path-edges-apart = Рёбра траектории не сходятся конец в конец в одну цепь. Выберите рёбра, идущие одно за другим.
# A sweep refusal: edges of the path are no longer on the body.
kernel-path-edges-lost = { $lost ->
    [one] { $lost } ребро траектории больше не лежит на теле: тело перестроилось без него. Укажите рёбра траектории заново.
    [few] { $lost } ребра траектории больше не лежат на теле: тело перестроилось без них. Укажите рёбра траектории заново.
    [many] { $lost } рёбер траектории больше не лежат на теле: тело перестроилось без них. Укажите рёбра траектории заново.
   *[other] { $lost } рёбер траектории больше не лежат на теле: тело перестроилось без них. Укажите рёбра траектории заново.
}
# Part of kernel-path-broken: the first piece of the path has zero length.
kernel-path-no-start-direction = её первый участок нулевой длины, и у неё нет направления в начале
# Part of kernel-path-broken: the curves of the path do not join.
kernel-path-not-joined = её кривые не сходятся конец в конец в одну цепь
# Part of kernel-path-broken: the path is too short.
kernel-path-too-short = она слишком короткая
# A split refusal: the plane crosses no face of the body.
kernel-plane-crosses-no-face = Плоскость не пересекает ни одной грани тела. Переместите плоскость так, чтобы она резала тело.
# A thicken refusal: the plate did not join the body.
kernel-plate-not-joined = Пластина не соединилась с телом. Проверьте, что грань касается тела и толщина идёт в нужную сторону.
# A revolve refusal: the profile crosses the axis.
kernel-profile-crosses-axis = Профиль пересекает ось вращения. Отодвиньте профиль от оси или нарисуйте половину сечения, прилегающую к оси.
# A profile operation refusal: the profile does not close into a face.
kernel-profile-not-closed = Профиль не замыкается в грань. Замкните контур в эскизе.
# A push of a face refusal: a curved face moves only between flat neighbours.
kernel-push-curved-face = Кривая грань сдвигается только между плоскими соседями. Выберите плоскую грань или кривую грань между плоскими.
# A push of a face refusal; $stage is one of kernel-push-stage-*.
kernel-push-not-built = Грань не сдвинулась: { $stage }. Возьмите расстояние меньше.
# Part of kernel-push-not-built: the step that did not come out.
kernel-push-stage-offset = смещение кривой грани не замкнулось в тело
# Part of kernel-push-not-built: the step that did not come out.
kernel-push-stage-result = после сдвига грани тело оказалось пустым
# Part of kernel-push-not-built: the step that did not come out.
kernel-push-stage-tool = из грани не удалось построить тело, которое её сдвигает
# A hole refusal: the counterbore or countersink is not wider than the hole.
kernel-recess-not-wider = Цековка или зенковка { $recess } не шире отверстия { $hole }, и уступа нет. Сделайте её шире отверстия.
# Part of kernel-mesh-not-recognised: the step that did not come out.
kernel-recognise-stage-faces = по найденным контурам не построилось ни одной грани
# Part of kernel-mesh-not-recognised: the step that did not come out.
kernel-recognise-stage-regions = сетка не разделилась на поверхности
# Part of kernel-mesh-not-recognised: the step that did not come out.
kernel-recognise-stage-sew = грани не сшились в тело
# A removal of faces refusal: the body could not be closed after it.
kernel-remove-faces-not-closed = После удаления граней тело не закрылось: соседние грани не продлеваются до встречи. Удаляйте элемент целиком (отверстие вместе с дном, бобышку вместе с верхом) или меньше граней.
# A removal of faces refusal: the body has as many faces as before.
kernel-removed-no-face = Ни одна грань не удалена: тело вернулось с тем же числом граней. Выберите грани заново.
# Part of kernel-blend-not-built: which edges.
kernel-scope-every-edge = на всех рёбрах тела
# Part of kernel-blend-not-built: which edges.
kernel-scope-these-edges = на выбранных рёбрах
# A loft refusal: one section does not close; $section counts from 1.
kernel-section-not-closed = Сечение { $section } из { $of } не замыкается в контур. Замкните контур в его эскизе.
# A fault: the saved geometry of a body cannot be read.
kernel-shape-bytes-unreadable = Сохранённую геометрию тела не удаётся прочитать. Перестройте модель; если это повторится, сохраните проект и сообщите о проблеме.
# A shell refusal; $stage is one of kernel-shell-stage-*.
kernel-shell-not-built = Оболочка не построилась: { $stage }{ $cause }. Попробуйте другую толщину стенки или сделайте оболочку раньше в ленте, пока тело проще.
# A shell refusal: the body is made of several closed shells.
kernel-shell-of-multi-shell-body = { $shells ->
    [one] Тело из { $shells } оболочки нельзя превратить в оболочку целиком: оно уже полое или собрано из копий. Сделайте оболочку раньше, до массива, зеркала или второй оболочки.
    [few] Тело из { $shells } оболочек нельзя превратить в оболочку целиком: оно уже полое или собрано из копий. Сделайте оболочку раньше, до массива, зеркала или второй оболочки.
    [many] Тело из { $shells } оболочек нельзя превратить в оболочку целиком: оно уже полое или собрано из копий. Сделайте оболочку раньше, до массива, зеркала или второй оболочки.
   *[other] Тело из { $shells } оболочек нельзя превратить в оболочку целиком: оно уже полое или собрано из копий. Сделайте оболочку раньше, до массива, зеркала или второй оболочки.
}
# Part of kernel-shell-not-built: the step that did not come out.
kernel-shell-stage-halves = две половины стенки по центру не соединились
# Part of kernel-shell-not-built: the step that did not come out.
kernel-shell-stage-offset = грани не смещаются в стенку
# Part of kernel-shell-not-built: the step that did not come out.
kernel-shell-stage-opening = открываемую грань не удалось прорезать сквозь стенку
# Part of kernel-shell-not-built: the step that did not come out.
kernel-shell-stage-wall = стенку не удалось вырезать из тела
# Part of kernel-shell-not-built: why the kernel could not offset the faces, after the step.
kernel-offset-cause-unsaid = ; ядро не назвало причину
# Part of kernel-shell-not-built: why the kernel could not offset the faces, after the step.
kernel-offset-cause-bad-normals = ; у грани в какой-то точке нет направления наружу: её поверхность там складывается или сужается в точку
# Part of kernel-shell-not-built: why the kernel could not offset the faces, after the step.
kernel-offset-cause-c0 = ; у грани внутри излом
# Part of kernel-shell-not-built: why the kernel could not offset the faces, after the step.
kernel-offset-cause-not-connected = ; то, что осталось после вскрытий, не держится вместе
# Part of kernel-shell-not-built: why the kernel could not offset the faces, after the step.
kernel-offset-cause-trim-edges = ; смещённые грани не удалось обрезать там, где они встречаются
# Part of kernel-shell-not-built: why the kernel could not offset the faces, after the step.
kernel-offset-cause-fuse-vertices = ; углы смещённых граней не удалось свести
# Part of kernel-shell-not-built: why the kernel could not offset the faces, after the step.
kernel-offset-cause-extend-edge = ; смещённую грань не удалось продлить до соседней
# Part of kernel-shell-not-built: why the kernel could not offset the faces, after the step.
kernel-offset-cause-mixed = ; вдоль одного ребра две грани сходятся местами гладко, местами под углом
# Part of kernel-shell-not-built: why the kernel could not offset the faces, after the step.
kernel-offset-cause-degenerated-face = ; грань вывернулась бы: стенка толще её самого тугого изгиба
# Part of kernel-shell-not-built: why the kernel could not offset the faces, after the step.
kernel-offset-cause-no-faces = ; у стенки не вышло ни одной грани
# A shell refusal: the wall is at least as thick as the smallest rounding of the body.
kernel-shell-thickness-over-round = Стенка { $thickness } не тоньше самого мелкого скругления тела ({ $round }): смещение съедает его целиком, и оболочка не строится. Возьмите стенку тоньше { $round } или увеличьте скругление.
# Part of kernel-not-above-zero: which size.
kernel-size-angle = угол
# Part of kernel-not-above-zero: which size.
kernel-size-depth = глубина
# Part of kernel-not-above-zero: which size.
kernel-size-diameter = диаметр
# Part of kernel-not-above-zero: which size.
kernel-size-distance = расстояние
# Part of kernel-not-above-zero: which size.
kernel-size-height = высота
# Part of kernel-not-above-zero: which size.
kernel-size-lead = ход винтовой линии
# Part of kernel-not-above-zero: which size.
kernel-size-leg = катет фаски
# Part of kernel-not-above-zero: which size.
kernel-size-length = длина
# Part of kernel-not-above-zero: which size.
kernel-size-radius = радиус
# Part of kernel-not-above-zero: which size.
kernel-size-starts = число заходов
# Part of kernel-not-above-zero: which size.
kernel-size-chord = хорда
# Part of kernel-not-above-zero: which size.
kernel-size-surface-radius = радиус поверхности, по которой идёт винтовая линия
# Part of kernel-not-above-zero: which size.
kernel-size-thickness = толщина
# A refusal: the body has no solid at the place asked; $solid counts from 1.
kernel-solid-missing = { $solids ->
    [one] У тела нет части номер { $solid }: в нём { $solids } часть. Выберите существующую часть.
    [few] У тела нет части номер { $solid }: в нём { $solids } части. Выберите существующую часть.
    [many] У тела нет части номер { $solid }: в нём { $solids } частей. Выберите существующую часть.
   *[other] У тела нет части номер { $solid }: в нём { $solids } частей. Выберите существующую часть.
}
# A fault: an operation that makes a body from nothing was given a body.
kernel-source-unused = Операции передано тело, которое она не использует. Сохраните проект и сообщите о проблеме.
# A split refusal: the body fell into another number of pieces than asked.
kernel-split-piece-count = { $got ->
    [one] Тело делится на { $got } часть вместо { $asked }. Переместите плоскость или задайте число частей заново.
    [few] Тело делится на { $got } части вместо { $asked }. Переместите плоскость или задайте число частей заново.
    [many] Тело делится на { $got } частей вместо { $asked }. Переместите плоскость или задайте число частей заново.
   *[other] Тело делится на { $got } частей вместо { $asked }. Переместите плоскость или задайте число частей заново.
}
# A stitch refusal: the sheets do not touch.
kernel-stitch-nothing-joined = Ничего не сшито: у выбранных листов нет общих кромок, они не касаются. Выберите листы, стыкующиеся кромка к кромке.
# Said when the person stopped the work.
kernel-stopped = Операция остановлена.
# A replacement of faces refusal: the sheet does not close the opening.
kernel-surface-does-not-close = { $free ->
    [one] Поверхность не закрывает проём: { $free } кромка осталась без пары. Стройте заплатку по тем же кромкам, что обводят заменяемые грани.
    [few] Поверхность не закрывает проём: { $free } кромки остались без пары. Стройте заплатку по тем же кромкам, что обводят заменяемые грани.
    [many] Поверхность не закрывает проём: { $free } кромок остались без пары. Стройте заплатку по тем же кромкам, что обводят заменяемые грани.
   *[other] Поверхность не закрывает проём: { $free } кромок остались без пары. Стройте заплатку по тем же кромкам, что обводят заменяемые грани.
}
# A sweep refusal: the profile could not be carried along the path.
kernel-sweep-not-built = Профиль не удалось провести вдоль траектории. Проверьте, что профиль стоит в начале траектории поперёк неё.
# A sweep refusal: the profile stopped being a face when carried to the start of the path.
kernel-sweep-profile-lost = При переносе к началу траектории профиль перестал быть гранью. Поставьте профиль в начало траектории.
# A thicken refusal: the face cannot be made a plate of this thickness.
kernel-thicken-not-built = Из грани не получается пластина этой толщины. Возьмите толщину меньше.
# A helical feature refusal: more starts than can be built.
kernel-too-many-starts = { $starts ->
    [one] Задан { $starts } заход, а строится не больше { $limit }. Уменьшите число заходов.
    [few] Задано { $starts } захода, а строится не больше { $limit }. Уменьшите число заходов.
    [many] Задано { $starts } заходов, а строится не больше { $limit }. Уменьшите число заходов.
   *[other] Задано { $starts } заходов, а строится не больше { $limit }. Уменьшите число заходов.
}
# A primitive refusal: the tube of a torus is not thinner than its ring.
kernel-torus-through-itself = Трубка не тоньше кольца, и такой тор проходит сквозь себя. Сделайте радиус трубки меньше радиуса кольца.
# A trim refusal: the tool does not divide the body.
kernel-trim-divides-nothing = Инструмент не делит тело: отрезать нечего. Переместите инструмент так, чтобы он прорезал тело.
# A trim refusal: no piece lies on the side to keep.
kernel-trim-keeps-nothing = На сохраняемой стороне нет ни одной части. Переключите сохраняемую сторону.
# A fault: the profile came in a layout of another version.
kernel-wire-version = Профиль пришёл в записи версии { $got }, которую эта программа не читает. Сохраните проект и сообщите о проблеме.
# An export fault: a body to write is not built.
kernel-write-body-not-held = Тело для экспорта не построено. Перестройте модель и повторите экспорт.
# An export fault: the file could not be written.
kernel-write-failed = Файл { $format } не удалось записать. Проверьте, что в папку можно писать и на диске есть место.
