### Повідомлення про помилки. Ядро повертає КОД; тут — слова для нього.
### Підстановки { $name } передають дані з ядра — їх не можна вилучати, це не прикраса.

## Операція не вдалася в геометричному ядрі.
## Підказка в дужках — типова причина; вона заощаджує звернення до підтримки.

## Операції потрібне справжнє ядро OCCT (відповіла заглушка).
## Користувач зазвичай цього не бачить — отже, збірка без ядра.

## Входи, яких немає або які застаріли

## Площини-посилання

## Значення, у яких немає сенсу

error-surface-does-not-close = Поверхня не збіглася з прорізом: { $n } кромок залишилися без пари. Схоже, вибрано різні межі — будувати латочку потрібно за тими ж кромками, що обводять замінну грань

## Різьба та шнек

warn-import-kept-as-it-came = Тіло з файлу не пройшло перевірки й не виправилося, тому залишене таким, яким його зберігає файл; операція над ним може відмовити — відкрийте файл у програмі, де його зроблено, і виведіть знову або перевірте його допуск

## Ізоляція: геометрія належить деталі

## Порожні результати

## Збірка

## Вирази

error-expr-unknown-char = Невідомий символ «{ $what }»
error-expr-unknown-fn = Невідома функція «{ $what }»
error-expr-unknown-name = невідома назва: { $what } — немає такого параметра
error-expr-needs-one-arg = { $what }() очікує один аргумент
error-expr-needs-two-args = { $what }() очікує два аргументи
error-expr-expected-paren = Очікувалася «)»
error-expr-expected-paren-after-args = Очікувалася «)» після аргументів
error-expr-unexpected-token = Неочікуваний токен { $what }
error-expr-unexpected-end = вираз обривається: очікувалося число або назва
error-expr-trailing-input = Зайве введення біля «{ $what }»
error-expr-not-a-number = Результат не є числом (ділення на нуль?)
error-expr-too-deep = Формула вкладена глибше за { $limit } рівнів — дужки, функції, знаки чи степені одне в одному

## Повідомлення самого ядра — не перекладається: це діагностика, а не фраза для користувача.

io-iges-read-failed = IGES: файл не читається ({ $v })
io-iges-not-iges = Це не IGES: у файлі немає розділів, з яких він складається
io-iges-no-curves = IGES: у файлі немає ані поверхонь, ані кривих, які можна показати
io-obj-read-failed = OBJ: файл не читається ({ $v })
io-obj-bad-line = OBJ: рядок { $v } не розібрано
io-obj-bad-index = OBJ: у рядку { $v } грань посилається на вершину, якої немає
io-obj-no-faces = OBJ: у файлі немає жодної грані
io-obj-no-triangles = OBJ: записувати нічого
io-obj-write-failed = OBJ: запис не вдався ({ $v })
io-obj-not-finite-line = OBJ: значення в рядку { $v } не є скінченним числом ({ $w })
io-ply-read-failed = PLY: файл не читається ({ $v })
io-ply-not-ply = Це не PLY: файл не починається із заголовка PLY
io-ply-bad-header = PLY: заголовок не розібрано
io-ply-truncated = PLY: файл обривається раніше, ніж обіцяє його заголовок
io-ply-bad-index = PLY: грань посилається на вершину, якої немає
io-ply-no-faces = PLY: у файлі немає жодної грані
io-ply-no-triangles = PLY: записувати нічого
io-ply-write-failed = PLY: запис не вдався ({ $v })
io-ply-not-finite-line = PLY: значення в рядку { $v } не є скінченним числом ({ $w })
io-ply-not-finite-vertex = PLY: координата вершини { $v } (байт { $w }) не є скінченним числом ({ $x })
io-gltf-read-failed = glTF: файл не читається ({ $v })
io-gltf-not-gltf = Це не glTF: у файлі немає опису сцени
io-gltf-truncated = glTF: двійковий файл обривається
io-gltf-bad-node = glTF: вузол сцени посилається на те, чого немає
io-gltf-no-positions = glTF: у сітки немає координат вершин
io-gltf-bad-index = glTF: трикутник посилається на вершину, якої немає
io-gltf-bad-accessor = glTF: дані сітки описано неправильно
io-gltf-no-buffer = glTF: у файлу немає двійкової частини, яку він називає
io-gltf-bad-buffer = glTF: вбудовані дані не розшифровуються
io-gltf-missing-buffer = glTF: поруч із файлом немає його даних «{ $v }»
io-gltf-no-meshes = glTF: у сцені немає жодної сітки
io-gltf-no-triangles = glTF: записувати нічого
io-gltf-write-failed = glTF: запис не вдався ({ $v })
io-gltf-not-finite = glTF: елемент { $w } аксесора { $v } (байт { $x }) не є скінченним числом ({ $y })
io-3mf-read-failed = 3MF: файл не читається ({ $v })
io-3mf-not-3mf = Це не 3MF: файл не є архівом пакета
io-3mf-no-model = 3MF: у пакеті немає моделі
io-3mf-bad-model = 3MF: модель описано неправильно
io-3mf-unknown-unit = 3MF: невідома одиниця «{ $v }»
io-3mf-bad-transform = 3MF: перетворення записано неправильно
io-3mf-no-object = 3MF: модель посилається на об'єкт { $v }, якого немає
io-3mf-bad-index = 3MF: трикутник посилається на вершину, якої немає
io-3mf-no-meshes = 3MF: у моделі немає жодної сітки
io-3mf-no-triangles = 3MF: записувати нічого
io-3mf-write-failed = 3MF: запис не вдався ({ $v })
io-3mf-not-finite-line = 3MF: значення в рядку { $v } не є скінченним числом ({ $w })
io-amf-read-failed = AMF: файл не читається ({ $v })
io-amf-not-amf = Це не AMF: у файлі немає розмітки AMF
io-xml-too-deep = Файл вкладено глибше ніж на { $v } рівнів, і він не читається
io-amf-unknown-unit = AMF: невідома одиниця «{ $v }»
io-amf-bad-vertex = AMF: вершину записано неправильно
io-amf-bad-triangle = AMF: трикутник записано неправильно
io-amf-bad-index = AMF: трикутник посилається на вершину, якої немає
io-amf-bad-constellation = AMF: сузір'я описано неправильно
io-amf-no-object = AMF: сузір'я посилається на об'єкт { $v }, якого немає
io-amf-no-meshes = AMF: у файлі немає жодної сітки
io-amf-no-triangles = AMF: записувати нічого
io-amf-write-failed = AMF: запис не вдався ({ $v })
io-amf-not-finite-line = AMF: значення в рядку { $v } не є скінченним числом ({ $w })

io-stl-read-failed = STL: файл не читається ({ $v })
io-stl-truncated = STL: файл обривається раніше, ніж закінчуються трикутники за його заголовком
io-stl-bad-facet = STL: грань не розібрано
io-stl-no-faces = STL: у файлі немає жодного трикутника
io-stl-no-triangles = STL: немає трикутників для експорту
io-stl-too-many-triangles = STL: забагато трикутників
io-stl-write-failed = STL: запис не вдався: { $v }
io-stl-not-finite-line = STL: значення в рядку { $v } не є скінченним числом ({ $w })
io-stl-not-finite-triangle = STL: координата трикутника { $v } (байт { $w }) не є скінченним числом ({ $x })

io-svg-empty-sketch = SVG: порожній ескіз
io-svg-too-deep = SVG: малюнок вкладено глибше ніж на { $v } рівнів, і він не читається
io-svg-write-failed = SVG: запис не вдався: { $v }
io-dxf-empty-sketch = DXF: порожній ескіз
io-dxf-write-failed = DXF: запис не вдався: { $v }
