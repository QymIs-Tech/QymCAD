// THE NAMES OF AN EXACT FILE IN UTF-8: a product of a STEP document, an entity of an IGES file. A name is the author's
// words, decoded as the file wrote them; a stand-in a writer puts where it was given none reads as no name.

#include "exchange.hpp"

#include <IGESBasic_Name.hxx>
#include <IGESData_IGESEntity.hxx>
#include <Interface_EntityIterator.hxx>
#include <TCollection_AsciiString.hxx>
#include <TCollection_HAsciiString.hxx>
#include <TDF_Label.hxx>
#include <TDataStd_Name.hxx>

namespace {

/// What the kernel's own writer calls a product it was given no name for: "... STEP translator 7.9 1". That is no
/// name of the author's, so it reads as none and the part is named after its file, as a part of an unnamed file is.
constexpr const char* QYM_WRITER_STAND_IN = "Open CASCADE STEP translator";

}  // namespace

std::string qym_step_name(const TDF_Label& l) {
    occ::handle<TDataStd_Name> n;
    if (l.IsNull() || !l.FindAttribute(TDataStd_Name::GetID(), n)) return std::string();
    // an extended string goes to UTF-8 when no stand-in is given
    const std::string s = TCollection_AsciiString(n->Get()).ToCString();
    return s.rfind(QYM_WRITER_STAND_IN, 0) == 0 ? std::string() : s;
}

/// A NAME AS AN IGES FILE WRITES IT, IN UTF-8. The bytes are UTF-8 when they are valid as that; otherwise they are
/// Windows-1251, the code page the print head of a report is written in - a letter a byte, and the Hollerith counts
/// agree (a seven-letter Cyrillic name written twice is 19H). The occurrence number a writer appends ("Belt:4 Belt:1")
/// is dropped: the name is the text before the first ":<digits>" that ends a word.
std::string qym_iges_name(const occ::handle<TCollection_HAsciiString> & h) {
    if (h.IsNull()) return std::string();
    std::string raw = h->ToCString();
    for (size_t i = 0; i < raw.size(); ++i) {
        if (raw[i] != ':') continue;
        size_t j = i + 1;
        while (j < raw.size() && raw[j] >= '0' && raw[j] <= '9') ++j;
        if (j > i + 1 && (j == raw.size() || raw[j] == ' ')) {
            raw.resize(i);
            break;
        }
    }
    while (!raw.empty() && raw.back() == ' ') raw.pop_back();
    bool utf8 = true;
    for (size_t i = 0; i < raw.size() && utf8;) {
        const unsigned char c = static_cast<unsigned char>(raw[i]);
        const size_t n = c < 0x80 ? 1 : (c >> 5) == 6 ? 2 : (c >> 4) == 14 ? 3 : (c >> 3) == 30 ? 4 : 0;
        if (n == 0 || i + n > raw.size()) utf8 = false;
        for (size_t k = 1; utf8 && k < n; ++k) utf8 = (static_cast<unsigned char>(raw[i + k]) & 0xC0) == 0x80;
        i += n != 0 ? n : 1;
    }
    if (utf8) return raw;
    std::string out;
    for (const char ch : raw) {
        const unsigned c = static_cast<unsigned char>(ch);
        // the Cyrillic block of Windows-1251; anything else outside ASCII keeps a stand-in rather than a wrong letter
        const unsigned cp = c < 0x80    ? c
                            : c >= 0xC0 ? 0x410 + (c - 0xC0)
                            : c == 0xA8 ? 0x401
                            : c == 0xB8 ? 0x451
                                        : 0xFFFD;
        if (cp < 0x80) {
            out.push_back(static_cast<char>(cp));
        } else if (cp < 0x800) {
            out.push_back(static_cast<char>(0xC0 | (cp >> 6)));
            out.push_back(static_cast<char>(0x80 | (cp & 0x3F)));
        } else {
            out.push_back(static_cast<char>(0xE0 | (cp >> 12)));
            out.push_back(static_cast<char>(0x80 | ((cp >> 6) & 0x3F)));
            out.push_back(static_cast<char>(0x80 | (cp & 0x3F)));
        }
    }
    return out;
}

/// A NAME AN ENTITY CARRIES AS A NAME PROPERTY (406, form 15). The short label of the directory entry is not taken:
/// writers put the entity's type there ("MSBO"), and a part called so says less than the file's name with a number.
std::string qym_iges_own_name(const occ::handle<IGESData_IGESEntity> & e) {
    Interface_EntityIterator props = e->Properties();
    for (props.Start(); props.More(); props.Next()) {
        const occ::handle<IGESBasic_Name> n = occ::down_cast<IGESBasic_Name>(props.Value());
        if (!n.IsNull()) return qym_iges_name(n->Value());
    }
    return std::string();
}
