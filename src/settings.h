#pragma once
#include "common.h"

inline bool writeAtomic(const fs::path& out,const string& data,bool replace=true) {
    auto tmp=out;tmp+=L".tmp-"+to_wstring(GetCurrentProcessId())+L"-"+to_wstring(GetTickCount64());
    HANDLE h=CreateFileW(tmp.c_str(),GENERIC_WRITE,0,nullptr,CREATE_NEW,FILE_ATTRIBUTE_NORMAL,nullptr);
    if(h==INVALID_HANDLE_VALUE)return false;
    DWORD written=0;
    bool ok=data.size()<UINT32_MAX && WriteFile(h,data.data(),(DWORD)data.size(),&written,nullptr)&&written==data.size();
    CloseHandle(h);
    if(ok && MoveFileExW(tmp.c_str(),out.c_str(),MOVEFILE_WRITE_THROUGH|(replace?MOVEFILE_REPLACE_EXISTING:0)))return true;
    DeleteFileW(tmp.c_str());return false;
}
struct Range {const char* key;int def,lo,hi;};
#define PLAYER_PREFS(X) \
 X(volume,80,0,200) X(boost,0,0,1) X(mute,0,0,1) X(rememberVolume,1,0,1) X(startVolume,80,0,100) \
 X(motion,2,0,2) X(glassPower,100,10,160) X(motionTime,100,40,200) X(sheen,1,0,1) X(accent,0,0,8) \
 X(theme,0,0,2) X(profile,0,0,3) X(rotate,0,0,3) X(flip,0,0,2) X(zoom,100,50,300) X(timelinePreview,1,0,1) \
 X(contrast,0,0,1) X(hints,1,0,1) X(osd,1,0,1) X(hideTime,25,5,80) X(uiScale,100,80,150) \
 X(alwaysTop,0,0,1) X(fullStart,0,0,1) X(pauseMin,1,0,1) X(clickPause,1,0,1) X(idleBars,0,0,1) \
 X(recent,0,0,1) X(resume,0,0,1) X(restoreQueue,0,0,1) X(rememberSize,1,0,1) X(historySize,25,5,100) \
 X(autoplay,1,0,1) X(repeat,0,0,2) X(shuffle,0,0,1) X(stopLast,0,0,1) X(speed,100,25,400) X(skip,10,1,120) \
 X(wheel,1,0,2) X(volumeStep,5,1,20) X(shortcuts,1,0,1) X(dblFull,1,0,1) X(wheelInvert,0,0,1) \
 X(fit,0,0,4) X(bright,100,0,200) X(contrastVideo,100,0,200) X(saturation,100,0,300) X(gamma,100,20,300) X(deinterlace,0,0,1) \
 X(audioDelay,0,-10000,10000) X(audioLang,0,0,4) X(soundChannel,0,0,4) X(eqOn,0,0,1) X(eqGain,0,-200,200) \
 X(subDelay,0,-10000,10000) X(subAuto,1,0,1) X(subLang,0,0,4) X(subSize,2,0,4) X(subOpacity,100,15,100) X(subColor,0,0,4) \
 X(subOutline,2,0,3) X(subBack,0,0,100) X(subBold,0,0,1) X(subPosition,0,0,200) X(subEncoding,0,0,3) \
 X(networkCache,1000,100,10000) X(fileCache,300,50,5000) X(hwDecode,0,0,1) X(dropLate,1,0,1) X(allowNetwork,1,0,1) \
 X(subFolders,0,0,1) X(thumbnails,1,0,1) X(queueNumbers,0,0,1) X(sideRight,0,0,1) X(showExt,1,0,1) X(remaining,0,0,1) \
 X(welcome,0,0,1) X(winW,1280,640,8192) X(winH,720,420,4320) X(maximize,0,0,1) X(subEnabled,1,0,1) X(language,0,0,2)
enum class Pref {
#define KEY(name,def,lo,hi) name,
    PLAYER_PREFS(KEY)
#undef KEY
    count
};
constexpr std::array<Range,(size_t)Pref::count> ranges{{
#define KEY(name,def,lo,hi) {#name,def,lo,hi},
    PLAYER_PREFS(KEY)
#undef KEY
}};
#undef PLAYER_PREFS
using P=Pref;
constexpr std::array<Color,9> accents={0xd37918,0xeb513a,0xe7b327,0x2cab54,0x1ba6bf,0x4284f4,0x9751e9,0xec5099,0xc0c0c0};
constexpr std::array<int,5> subColors={0xffffff,0xffff80,0x80eaff,0xb4ffb4,0xffccb0};
constexpr std::array<int,5> subSizes={20,18,16,12,6};
constexpr std::array<const char*,4> encodings={"","UTF-8","Windows-1250","ISO-8859-2"};
constexpr std::array<const char*,5> languages={"","pol,pl,polish","eng,en,english","deu,ger,de","fra,fre,fr"};

struct Settings {
    std::array<int,ranges.size()> v{};
    std::array<int,10> eq{};
    vector<wstring> recent,favorites,session,directories;
    std::map<wstring,i64> resume;
    fs::path dir;
    Settings(){reset();}
    static constexpr Range range(P key){return ranges[size_t(key)];}
    int operator[](P key)const{return v[size_t(key)];}
    void set(P key,int value){auto r=range(key);v[size_t(key)]=clamp(value,r.lo,r.hi);}
    void toggle(P key){set(key,!(*this)[key]);}
    Color accent()const {return accents[(*this)[P::accent]];}
    void reset(){for(size_t i=0;i<v.size();i++)v[i]=ranges[i].def;eq.fill(0);}
    void normalize(){
        if(!(*this)[P::boost])set(P::volume,min(100,(*this)[P::volume]));
        if(!(*this)[P::recent])recent.clear();
        if(!(*this)[P::resume])resume.clear();
        if(!(*this)[P::restoreQueue])session.clear();
        if(recent.size()>size_t((*this)[P::historySize]))recent.resize((*this)[P::historySize]);
    }
    void addRecent(const wstring &path) {
        if(!(*this)[P::recent]||isURL(path))return;
        auto k=fileKey(path);std::erase_if(recent,[&](auto &s){return fileKey(s)==k;});
        recent.insert(recent.begin(),path);normalize();
    }
    bool load(fs::path where) {
        dir=std::move(where);
        std::ifstream in(dir/L"settings.txt",std::ios::binary);
        if(!in)return false;
        string line;size_t bytes=0;
        while(std::getline(in,line) && (bytes+=line.size())<8*1024*1024) {
            if(line.size()>65536) continue;
            auto at=line.find('=');if(at==string::npos) continue;
            string name=line.substr(0,at),val=line.substr(at+1);
            if(!val.empty()&&val.back()=='\r') val.pop_back();
            if(val.empty())continue;
            if(name=="fav"||name=="dir"||name=="queue"||name=="recentFile"){
                auto path=wide(val);
                if(isURL(path)||!fs::path(path).is_absolute())continue;
                auto &list=name=="fav"?favorites:name=="dir"?directories:name=="queue"?session:recent;
                if(list.size()<10000)list.emplace_back(std::move(path));
            } else if(name=="time") {
                auto split=val.find('|');if(split==string::npos||resume.size()>500)continue;
                auto path=wide(val.substr(split+1));if(!isURL(path))resume[path]=std::strtoll(val.c_str(),nullptr,10);
            } else if(name=="eq") {
                std::istringstream s(val);for(auto &band:eq){int n=0;if(s>>n)band=clamp(n,-200,200);}
            } else {
                for(size_t i=0;i<ranges.size();i++)if(name==ranges[i].key){set(P(i),(int)std::strtol(val.c_str(),nullptr,10));break;}
            }
        }
        normalize();
        if(!(*this)[P::rememberVolume]){set(P::volume,(*this)[P::startVolume]);set(P::mute,0);}
        return true;
    }
    bool save() {
        if(dir.empty())return false;
        normalize();
        std::error_code ec;fs::create_directories(dir,ec);if(ec)return false;
        std::ostringstream s;s<<"# Betterer Player 1\n";
        for(size_t i=0;i<v.size();i++)s<<ranges[i].key<<"="<<v[i]<<"\n";
        s<<"eq=";for(int n:eq)s<<n<<" ";s<<"\n";
        auto lines=[&](const char* key,const vector<wstring> &list) {
            for(const auto &item:list)if(!item.empty()&&!isURL(item)&&item.find_first_of(L"\r\n")==wstring::npos)
                s<<key<<"="<<utf8(item)<<"\n";
        };
        lines("fav",favorites);lines("dir",directories);lines("queue",session);lines("recentFile",recent);
        for(auto &[key,time]:resume)if(!isURL(key)&&key.find_first_of(L"\r\n|")==wstring::npos)s<<"time="<<time<<"|"<<utf8(key)<<"\n";
        return writeAtomic(dir/L"settings.txt",s.str());
    }
};
