### Сообщения об ошибках. Ядро сообщает КОД; здесь — слова к нему.
### Подстановки { $name } несут данные из ядра — их нельзя выкидывать, это не украшение.

## Операция не удалась в геометрическом ядре.
## Подсказка в скобках — обычная причина; она экономит обращение в поддержку.

## Операции нужно настоящее ядро OCCT (ответила заглушка).
## Пользователь обычно этого не видит — значит, сборка без ядра.

## Входы, которых нет или которые устарели

## Плоскости-ссылки

## Значения, в которых нет смысла

error-surface-does-not-close = Поверхность не совпала с проёмом: { $n } кромок остались без пары. Похоже, выбраны разные границы — строить заплатку надо по тем же кромкам, что обводят заменяемую грань

## Резьба и шнек

warn-import-kept-as-it-came = Тело из файла не прошло проверки и не исправилось, поэтому оставлено таким, каким его хранит файл; операция над ним может отказать — откройте файл в программе, где он сделан, и выведите заново либо проверьте его допуск

## Изоляция: геометрия принадлежит детали

## Пустые результаты

## Сборка

## Выражения

error-expr-unknown-char = Неизвестный символ «{ $what }»
error-expr-unknown-fn = Неизвестная функция «{ $what }»
error-expr-unknown-name = неизвестное имя: { $what } — нет такого параметра
error-expr-needs-one-arg = { $what }() ждёт один аргумент
error-expr-needs-two-args = { $what }() ждёт два аргумента
error-expr-expected-paren = Ожидалась «)»
error-expr-expected-paren-after-args = Ожидалась «)» после аргументов
error-expr-unexpected-token = Неожиданный токен { $what }
error-expr-unexpected-end = выражение обрывается: ждали число или имя
error-expr-trailing-input = Лишний ввод у «{ $what }»
error-expr-not-a-number = Результат не число (деление на ноль?)
error-expr-too-deep = Формула вложена глубже { $limit } уровней — скобки, функции, знаки или степени друг в друге

## Сообщение самого ядра — не переводится: это диагностика, а не фраза для пользователя.

io-iges-read-failed = IGES: файл не читается ({ $v })
io-iges-not-iges = Это не IGES: в файле нет разделов, из которых он состоит
io-iges-no-curves = IGES: в файле нет ни поверхностей, ни кривых, которые можно показать
io-obj-read-failed = OBJ: файл не читается ({ $v })
io-obj-bad-line = OBJ: строка { $v } не разобрана
io-obj-bad-index = OBJ: в строке { $v } грань ссылается на вершину, которой нет
io-obj-no-faces = OBJ: в файле нет ни одной грани
io-obj-no-triangles = OBJ: записывать нечего
io-obj-write-failed = OBJ: запись не удалась ({ $v })
io-obj-not-finite-line = OBJ: значение в строке { $v } не является конечным числом ({ $w })
io-ply-read-failed = PLY: файл не читается ({ $v })
io-ply-not-ply = Это не PLY: файл не начинается с заголовка PLY
io-ply-bad-header = PLY: заголовок не разобран
io-ply-truncated = PLY: файл обрывается раньше, чем обещает его заголовок
io-ply-bad-index = PLY: грань ссылается на вершину, которой нет
io-ply-no-faces = PLY: в файле нет ни одной грани
io-ply-no-triangles = PLY: записывать нечего
io-ply-write-failed = PLY: запись не удалась ({ $v })
io-ply-not-finite-line = PLY: значение в строке { $v } не является конечным числом ({ $w })
io-ply-not-finite-vertex = PLY: координата вершины { $v } (байт { $w }) не является конечным числом ({ $x })
io-gltf-read-failed = glTF: файл не читается ({ $v })
io-gltf-not-gltf = Это не glTF: в файле нет описания сцены
io-gltf-truncated = glTF: двоичный файл обрывается
io-gltf-bad-node = glTF: узел сцены ссылается на то, чего нет
io-gltf-no-positions = glTF: у сетки нет координат вершин
io-gltf-bad-index = glTF: треугольник ссылается на вершину, которой нет
io-gltf-bad-accessor = glTF: данные сетки описаны неверно
io-gltf-no-buffer = glTF: у файла нет двоичной части, которую он называет
io-gltf-bad-buffer = glTF: встроенные данные не расшифровываются
io-gltf-missing-buffer = glTF: рядом с файлом нет его данных «{ $v }»
io-gltf-no-meshes = glTF: в сцене нет ни одной сетки
io-gltf-no-triangles = glTF: записывать нечего
io-gltf-write-failed = glTF: запись не удалась ({ $v })
io-gltf-not-finite = glTF: элемент { $w } аксессора { $v } (байт { $x }) не является конечным числом ({ $y })
io-3mf-read-failed = 3MF: файл не читается ({ $v })
io-3mf-not-3mf = Это не 3MF: файл не является архивом пакета
io-3mf-no-model = 3MF: в пакете нет модели
io-3mf-bad-model = 3MF: модель описана неверно
io-3mf-unknown-unit = 3MF: неизвестная единица «{ $v }»
io-3mf-bad-transform = 3MF: преобразование записано неверно
io-3mf-no-object = 3MF: модель ссылается на объект { $v }, которого нет
io-3mf-bad-index = 3MF: треугольник ссылается на вершину, которой нет
io-3mf-no-meshes = 3MF: в модели нет ни одной сетки
io-3mf-no-triangles = 3MF: записывать нечего
io-3mf-write-failed = 3MF: запись не удалась ({ $v })
io-3mf-not-finite-line = 3MF: значение в строке { $v } не является конечным числом ({ $w })
io-amf-read-failed = AMF: файл не читается ({ $v })
io-amf-not-amf = Это не AMF: в файле нет разметки AMF
io-xml-too-deep = Файл вложен глубже { $v } уровней и не читается
io-amf-unknown-unit = AMF: неизвестная единица «{ $v }»
io-amf-bad-vertex = AMF: вершина записана неверно
io-amf-bad-triangle = AMF: треугольник записан неверно
io-amf-bad-index = AMF: треугольник ссылается на вершину, которой нет
io-amf-bad-constellation = AMF: созвездие описано неверно
io-amf-no-object = AMF: созвездие ссылается на объект { $v }, которого нет
io-amf-no-meshes = AMF: в файле нет ни одной сетки
io-amf-no-triangles = AMF: записывать нечего
io-amf-write-failed = AMF: запись не удалась ({ $v })
io-amf-not-finite-line = AMF: значение в строке { $v } не является конечным числом ({ $w })

io-stl-read-failed = STL: файл не читается ({ $v })
io-stl-truncated = STL: файл обрывается раньше, чем кончаются треугольники, которые считает его заголовок
io-stl-bad-facet = STL: грань не разобрана
io-stl-no-faces = STL: в файле нет ни одного треугольника
io-stl-no-triangles = STL: нет треугольников для экспорта
io-stl-too-many-triangles = STL: слишком много треугольников
io-stl-write-failed = STL: запись не удалась: { $v }
io-stl-not-finite-line = STL: значение в строке { $v } не является конечным числом ({ $w })
io-stl-not-finite-triangle = STL: координата треугольника { $v } (байт { $w }) не является конечным числом ({ $x })

io-svg-empty-sketch = SVG: пустой эскиз
io-svg-too-deep = SVG: рисунок вложен глубже { $v } уровней и не читается
io-svg-write-failed = SVG: запись не удалась: { $v }
io-dxf-empty-sketch = DXF: пустой эскиз
io-dxf-write-failed = DXF: запись не удалась: { $v }
