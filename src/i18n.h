#pragma once
#include <windows.h>
#include <atomic>
#include <string_view>
#include <unordered_map>

namespace language {
    enum Choice { Windows, English, Polish };
    inline bool isPolish(int choice) {
        return choice==Polish||(choice==Windows&&PRIMARYLANGID(GetUserDefaultUILanguage())==LANG_POLISH);
    }
    inline std::atomic_bool polish=isPolish(Windows);
    inline void select(int choice) {polish.store(isPolish(choice),std::memory_order_relaxed);}
}

// Only explicit UI strings pass through here. Never translate file names,
// metadata, network addresses or messages supplied by the playback engine.
inline const wchar_t* tr(const wchar_t* english) {
    if(!language::polish.load(std::memory_order_relaxed))return english;
    static const std::unordered_map<std::wstring_view,const wchar_t*> translations={
        #include "../locales/pl.inc"
    };
    auto found=translations.find(english);
    return found==translations.end()?english:found->second;
}
