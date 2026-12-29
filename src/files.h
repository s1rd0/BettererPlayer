#pragma once
#include "settings.h"

enum class FileType {Other,Directory,Video,Sound,Subtitle,Playlist};
enum class Purpose {Media,Enqueue,Folder,Library,Subtitle,SubFolder,Audio,Playlist,SavePlaylist,SaveSnapshot,ConvertSource,ConvertDest,MediaRoot};
inline bool saving(Purpose p){return p==Purpose::SavePlaylist||p==Purpose::SaveSnapshot||p==Purpose::ConvertDest;}
inline bool folderOnly(Purpose p){return p==Purpose::Folder||p==Purpose::Library||p==Purpose::SubFolder||p==Purpose::MediaRoot;}
inline FileType fileType(const fs::path& path) {
    auto ext=lower(path.extension().wstring());
    if(ext.empty()||ext.size()>12)return FileType::Other;
    auto has=[&](wstring_view items){return items.find(L" "+ext+L" ")!=wstring_view::npos;};
    if(has(L" .avi .mkv .m4v .mp4 .mov .webm .ogv .mpeg .mpg .vob .ts .mts .m2ts .m2t .3gp .3g2 .asf .wmv .flv .f4v .divx .mxf .mjpg .mjpeg .mpe .mpv .mp2v .m1v .m2v .rm .rmvb .h264 .h265 .hevc .av1 .dv .ogm .iso .wtv .y4m .mks .264 .265 "))return FileType::Video;
    if(has(L" .mp3 .ogg .wav .aac .aif .aifc .aiff .m4a .m4b .m4p .flac .wma .opus .mpc .mp2 .ac3 .amr .ape .alac .dts .eac3 .mka .oga .au .mid .midi .tak .tta .wv .w64 .xm .mod .s3m .it .spx .caf .mpa .ra .dsf .dff "))return FileType::Sound;
    if(has(L" .srt .ass .ssa .vtt .sub .idx .sbv .smi .sami .ttml .usf .aqt .jss .mpl .psb .rt .scc .stl .txt .sup "))return FileType::Subtitle;
    if(has(L" .m3u .m3u8 .pls .xspf "))return FileType::Playlist;
    return FileType::Other;
}
inline bool playable(FileType t){return t==FileType::Sound||t==FileType::Video;}
inline bool accepts(Purpose p,FileType type) {
    if(type==FileType::Directory)return true;
    if(folderOnly(p))return false;
    if(p==Purpose::Subtitle)return type==FileType::Subtitle;
    if(p==Purpose::Audio)return type==FileType::Sound;
    if(p==Purpose::Playlist||p==Purpose::SavePlaylist)return type==FileType::Playlist;
    if(p==Purpose::ConvertSource)return playable(type);
    return playable(type)||type==FileType::Playlist;
}
struct Record {
    fs::path path;
    FileType type=FileType::Other;
    uint64_t bytes=0;
    wstring name,search;
};
inline bool natural(const wstring &a,const wstring &b){return StrCmpLogicalW(a.c_str(),b.c_str())<0;}
inline vector<fs::path> drives(bool optical=false) {
    vector<fs::path> result;
    DWORD mask=GetLogicalDrives();
    for(wchar_t letter=L'A';letter<=L'Z';++letter,mask>>=1){
        if(!(mask&1))continue;
        wstring d{letter,L':',L'\\'};UINT type=GetDriveTypeW(d.c_str());
        if(optical?type==DRIVE_CDROM:(type==DRIVE_FIXED||type==DRIVE_REMOVABLE||type==DRIVE_RAMDISK))result.emplace_back(d);
    }
    return result;
}
struct Listing {
    fs::path dir;
    Purpose purpose=Purpose::Media;
    bool recursive=false,all=false,mediaOnly=false;
    vector<Record> files;
    wstring error;
    bool limited=false;
};
inline Listing enumerate(Listing result,const std::function<bool()>& cancelled=[](){return false;}) {
    std::error_code ec;
    auto add=[&](const fs::directory_entry& ent) {
        auto path=ent.path();
        auto attr=GetFileAttributesW(path.c_str());
        if(attr==INVALID_FILE_ATTRIBUTES||(attr&(FILE_ATTRIBUTE_HIDDEN|FILE_ATTRIBUTE_SYSTEM)))return;
        auto type=(attr&FILE_ATTRIBUTE_DIRECTORY)?FileType::Directory:fileType(path);
        if(result.mediaOnly&&!playable(type))return;
        if(!result.all&&!accepts(result.purpose,type))return;
        uint64_t size=0;
        if(type!=FileType::Directory){std::error_code err;size=ent.file_size(err);if(err)size=0;}
        auto name=path.filename().wstring();
        result.files.push_back({std::move(path),type,size,name,lower(name)});
    };
    if(result.dir.empty()){
        for(auto& d:drives())result.files.push_back({d,FileType::Directory,0,d.wstring(),lower(d.wstring())});
        return result;
    }
    if(!fs::is_directory(result.dir,ec)){result.error=L"Nie można otworzyć tego folderu.";return result;}
    if(result.recursive){
        fs::recursive_directory_iterator it(result.dir,fs::directory_options::skip_permission_denied,ec),end;
        for(;it!=end&&!ec&&!cancelled();it.increment(ec)){
            if(result.files.size()>=20000){result.limited=true;break;}
            auto attr=GetFileAttributesW(it->path().c_str());
            if(it.depth()>32||(attr&(FILE_ATTRIBUTE_REPARSE_POINT|FILE_ATTRIBUTE_SYSTEM|FILE_ATTRIBUTE_HIDDEN)))it.disable_recursion_pending();
            add(*it);
        }
    }else{
        fs::directory_iterator it(result.dir,ec),end;
        for(;it!=end&&!ec&&!cancelled();it.increment(ec)){
            if(result.files.size()>=30000){result.limited=true;break;}add(*it);
        }
    }
    if(ec)result.error=L"Brak dostępu do zawartości folderu.";
    if(!cancelled())std::stable_sort(result.files.begin(),result.files.end(),[](auto& a,auto& b){
        if((a.type==FileType::Directory)!=(b.type==FileType::Directory))return a.type==FileType::Directory;
        return natural(a.name,b.name);
    });
    return result;
}

// A superseded directory request is dropped, including its partially collected rows.
class FolderReader {
    HWND wnd=nullptr;
    UINT event=WM_BROWSER_READY;
    std::mutex guard;std::condition_variable cv;
    std::optional<Listing> wanted,done;
    std::atomic_uint generation=0;
    std::atomic_bool terminate=false;
    std::thread worker;
    void loop(){
        while(!terminate) {
            std::unique_lock lock(guard);
            cv.wait(lock,[&]{return terminate||bool(wanted);});if(terminate)return;
            auto current=generation.load();auto task=std::move(*wanted);wanted.reset();lock.unlock();
            try{task=enumerate(std::move(task),[&]{return current!=generation.load();});}
            catch(...){task.error=L"Nie można odczytać tego folderu.";}
            lock.lock();if(current!=generation)continue;
            done=std::move(task);
            if(wnd)PostMessageW(wnd,event,0,0);
        }
    }
public:
    void launch(HWND window,UINT message=WM_BROWSER_READY){wnd=window;event=message;worker=std::thread([this]{loop();});}
    void request(Listing task){std::lock_guard lock(guard);++generation;wanted=std::move(task);done.reset();cv.notify_one();}
    void cancel(){std::lock_guard lock(guard);++generation;wanted.reset();done.reset();}
    std::optional<Listing> poll(){std::lock_guard lock(guard);return std::exchange(done,{});}
    ~FolderReader(){ {std::lock_guard lock(guard);terminate=true;++generation;}cv.notify_one();if(worker.joinable())worker.join();}
};
struct Browser {
    Purpose purpose=Purpose::Media;
    fs::path dir;
    vector<std::pair<wstring,fs::path>> places;
    vector<std::pair<wstring,fs::path>> trail;
    vector<fs::path> history;
    int point=-1,cursor=-1,from=-1;
    std::set<int> selected;
    vector<Record> files;
    vector<int> visible;
    wstring error;
    bool pending=false,showAll=false;
    fs::path overwrite;
    void initPlaces(){
        places={{L"Wideo",known(FOLDERID_Videos)},{L"Muzyka",known(FOLDERID_Music)},{L"Pobrane",known(FOLDERID_Downloads)},
                {L"Pulpit",known(FOLDERID_Desktop)},{L"Dokumenty",known(FOLDERID_Documents)},{L"Ten komputer",{}}};
        for(auto& d:drives())places.emplace_back(d.wstring(),d);
    }
    void filter(const wstring& text){
        visible.clear();selected.clear();from=cursor=-1;
        auto find=lower(trim(text));
        for(int i=0;i<int(files.size());++i) if(find.empty()||files[i].search.find(find)!=wstring::npos)visible.push_back(i);
    }
    void choose(int i,bool ctrl,bool shift){
        if(i<0||i>=(int)visible.size())return;
        bool multiple=purpose==Purpose::Media||purpose==Purpose::Enqueue||purpose==Purpose::Subtitle;
        if(!multiple)ctrl=shift=false;
        if(!ctrl)selected.clear();
        if(shift&&from>=0)for(int j=min(i,from);j<=max(i,from);j++)selected.insert(j);
        else {if(ctrl&&selected.contains(i))selected.erase(i);else selected.insert(i);from=i;}
        cursor=i;
    }
    void navigate(fs::path p,FolderReader &reader,bool add=true) {
        if(!p.empty())p=p.lexically_normal();
        if(!p.empty()&&p!=p.root_path()&&!p.has_filename())p=p.parent_path();
        trail.clear();
        for(auto parent=p;!parent.empty()&&trail.size()<12;parent=parent.parent_path()){
            auto knownPlace=std::find_if(places.begin(),places.end(),[&](auto& location){return location.second==parent;});
            if(knownPlace!=places.end()){trail.push_back(*knownPlace);break;}
            if(parent==parent.parent_path()){trail.emplace_back(parent.wstring(),parent);break;}
            trail.emplace_back(parent.filename().wstring(),parent);
        }
        std::reverse(trail.begin(),trail.end());
        if(add&&(history.empty()||history[point]!=p)) {
            history.resize(point+1);history.push_back(p);point++;
        }
        dir=std::move(p);overwrite.clear();pending=true;files.clear();filter(L"");error.clear();
        Listing q;q.dir=dir;q.purpose=purpose;q.all=showAll;reader.request(std::move(q));
    }
    void receive(Listing result,const wstring& search){
        pending=false;files=std::move(result.files);error=std::move(result.error);filter(search);
        if(result.limited)error=L"Pokazano pierwsze 30 000 pozycji.";
    }
};

inline wstring decodeFileURL(const wstring &raw) {
    // libVLC escapes local paths as UTF-8. PathCreateFromUrlW uses the system
    // ANSI code page for some percent escapes, changing e.g. "Łódź" on Windows.
    if(raw.size()>=11&&lower(raw.substr(0,8))==L"file:///"&&iswalpha(raw[8])&&raw[9]==L':'&&raw[10]==L'/'){
        auto bytes=utf8(raw.substr(8));string decoded;
        auto digit=[](char c){return c>='0'&&c<='9'?c-'0':c>='a'&&c<='f'?c-'a'+10:c>='A'&&c<='F'?c-'A'+10:-1;};
        for(size_t i=0;i<bytes.size();i++){
            char c=bytes[i];
            if(c=='%'&&i+2<bytes.size()){
                int hi=digit(bytes[i+1]),lo=digit(bytes[i+2]);
                if(hi>=0&&lo>=0){c=char(hi*16+lo);i+=2;}
            }
            if(c=='\0'||c=='\n'||c=='\r')return {};
            decoded+=c=='/'?'\\':c;
        }
        if(MultiByteToWideChar(CP_UTF8,MB_ERR_INVALID_CHARS,decoded.data(),int(decoded.size()),nullptr,0)>0)
            return wide(decoded);
    }
    wchar_t result[32768]{};DWORD len=(DWORD)std::size(result);
    if(SUCCEEDED(PathCreateFromUrlW(raw.c_str(),result,&len,0)))return result;
    return {};
}
inline vector<wstring> importList(const fs::path& path) {
    vector<wstring> result;
    std::error_code ec;
    if(fs::file_size(path,ec)>8*1024*1024||ec)return result;
    std::ifstream input(path,std::ios::binary);
    if(!input)return result;
    string data((std::istreambuf_iterator<char>(input)),{});
    if(data.empty())return result;
    auto encoding=MultiByteToWideChar(CP_UTF8,MB_ERR_INVALID_CHARS,data.data(),(int)data.size(),nullptr,0)>0?CP_UTF8:CP_ACP;
    wstring text=wide(data,encoding);
    auto ext=lower(path.extension().wstring());
    auto add=[&](wstring entry) {
        auto s=unquote(std::move(entry));
        if(s.empty()||s.size()>32767||s[0]==L'#'||s[0]==L':'||result.size()>=20000)return;
        if(lower(s.substr(0,7))==L"file://")s=decodeFileURL(s);
        if(s.empty())return;
        if(streamURL(s)){result.push_back(s);return;}
        if(isURL(s)||s.starts_with(L"\\\\")||s.starts_with(L"//"))return;
        fs::path p=s;
        if(p.is_relative())p=path.parent_path()/p;
        if(playable(fileType(p)))result.push_back(p.lexically_normal().wstring());
    };
    if(ext==L".xspf") {
        // Only <location> text is useful. Never process DTDs or executable options.
        size_t pos=0;
        while((pos=text.find(L"<location>",pos))!=wstring::npos) {
            pos+=10;auto end=text.find(L"</location>",pos);if(end==wstring::npos)break;
            auto s=text.substr(pos,end-pos);
            for(auto [entity,c] : std::initializer_list<std::pair<wstring,wchar_t>>{{L"&quot;",L'"'},{L"&apos;",L'\''},{L"&lt;",L'<'},{L"&gt;",L'>'},{L"&amp;",L'&'}})
                for(size_t n=0;(n=s.find(entity,n))!=wstring::npos;++n)s.replace(n,entity.size(),1,c);
            add(std::move(s));pos=end+11;
        }
    }else{
        std::wistringstream stream(text);wstring line;
        while(std::getline(stream,line)) {
            if(ext==L".pls"){
                if(!lower(line.substr(0,4)).starts_with(L"file"))continue;
                auto pos=line.find(L'=');if(pos==wstring::npos)continue;line.erase(0,pos+1);
            }
            add(std::move(line));
        }
    }
    return result;
}
inline bool saveList(const fs::path& path,const vector<wstring> &list,bool overwrite=false) {
    if(list.empty())return false;
    string out="#EXTM3U\r\n";
    for(auto &item:list){
        if(item.empty()||item.find_first_of(L"\r\n")!=wstring::npos)continue;
        out+=utf8(item)+"\r\n";
    }
    return writeAtomic(path,out,overwrite);
}
struct Mark {i64 time=0;wstring name;};
struct Item {
    wstring path,name;FileType type;
    i64 duration=-1;
    vector<Mark> marks;
    vector<wstring> subtitles,audio;
    unsigned long long uid;
    Item(wstring file,unsigned long long n):path(std::move(file)),name(displayName(path)),type(isURL(path)?FileType::Video:fileType(path)),uid(n){}
};
struct Queue {
    vector<Item> items;
    int index=-1;
    unsigned long long nextId=1;
    std::mt19937 rng{std::random_device{}()};
    vector<unsigned long long> previous,bag;
    int count()const{return (int)items.size();}
    bool valid(int i)const{return i>=0&&i<count();}
    Item* current(){return valid(index)?&items[index]:nullptr;}
    const Item* current()const{return valid(index)?&items[index]:nullptr;}
    unsigned long long id()const{return current()?current()->uid:0;}
    int locate(unsigned long long uid)const{
        for(int i=0;i<count();i++)if(items[i].uid==uid)return i;
        return -1;
    }
    void clear(){index=-1;items.clear();previous.clear();bag.clear();}
    vector<wstring> paths()const {vector<wstring> v;for(auto &i:items)v.push_back(i.path);return v;}
    int add(const vector<wstring>& files){
        int at=count();
        for(auto &p:files)if(!p.empty()&&count()<30000)items.emplace_back(p,nextId++);
        bag.clear();return at;
    }
    void erase(int i){
        if(!valid(i))return;
        items.erase(items.begin()+i);
        if(index==i)index=-1;else if(index>i)--index;
        bag.clear();
    }
    void move(int i,int to){
        if(!valid(i)||!valid(to)||i==to)return;
        auto active=id();
        auto tmp=std::move(items[i]);items.erase(items.begin()+i);items.insert(items.begin()+to,std::move(tmp));index=locate(active);
    }
    void sort(bool desc){
        auto active=id();std::stable_sort(items.begin(),items.end(),[&](const Item&a,const Item&b){return desc?natural(b.name,a.name):natural(a.name,b.name);});index=locate(active);
    }
    int next(int step,const Settings &s,bool automatic=false) {
        if(items.empty())return -1;
        if(!current())return 0;
        if(automatic&&s[P::repeat]==2)return index;
        if(automatic&&s[P::stopLast])return -1;
        if(s[P::shuffle]&&count()>1){
            if(step<0){
                while(!previous.empty()){int found=locate(previous.back());previous.pop_back();if(valid(found))return found;}
                return index;
            }
            if(bag.empty()){
                if(automatic&&!s[P::repeat]&&!previous.empty())return -1;
                for(auto& row:items)if(row.uid!=id())bag.push_back(row.uid);
                std::shuffle(bag.begin(),bag.end(),rng);
            }
            previous.push_back(id());if(previous.size()>1000)previous.erase(previous.begin());
            int out=locate(bag.back());bag.pop_back();return out;
        }
        int i=index+step;
        if(valid(i))return i;
        if(automatic&&!s[P::repeat])return -1;
        return step<0?count()-1:0;
    }
};
inline wstring subtitleKey(const fs::path& p) {
    wstring name=lower(p.stem().wstring());
    return name;
}
inline bool matchesSubtitle(const fs::path& movie,const fs::path& sub) {
    auto key=subtitleKey(movie),name=subtitleKey(sub);
    if(name==key)return true;
    if(!name.starts_with(key)||name.size()<=key.size()+1)return false;
    auto c=name[key.size()];
    return c==L'.'||c==L' '||c==L'_'||c==L'-';
}
