#pragma once
#include "renderer.h"
#include "thumbnails.h"

enum class Panel {None,Menu,Tracks,Quick,Queue,Prefs,Browse,Network,Info,About,Help,Onboard,Confirm,Jump,Disc,Match,Convert,Capture,Playlist,Profiles};
enum class Nav {Home,Videos,Music,Streams,Lists,Recent,Add};
enum class Page {General,Interface,Glass,Privacy,Controls,Playback,Video,Sound,Subs,Library,Network,Performance,Tools,About};
enum class Scroll {Side,Content,Left,Popup,Choice,Places,Count};
enum class Field {None,Path,Filter,Name,URL,StreamTitle,PrefSearch,SideSearch,HelpSearch,Jump,MarkName,ProfileName,ConvertName,PlaylistName,CaptureDevice,CaptureMic,Count};
enum class Act {
    None,Background,ToggleMenu,Minimize,Maximize,Fullscreen,Close,Sidebar,Folder,Video,
    Prev,Play,Stop,Next,Time,Seek,Duration,Mute,Volume,Sound,Subtitles,Gear,Queue,Title,
    Show,ClosePanel,Back,Tab,Switch,Setting,Adjust,Select,Pick,SettingsPage,ScrollBar,ToggleSection,
    Hotkeys,Edit,ClearText,Browse,Computer,ParentDir,PrevDir,NextDir,Place,Crumb,File,FileEnter,Accept,AllFiles,PickFolder,
    Stream,Disc,DiscType,DiscDrive,DiscStart,OpenRecent,Profile,SetProfile,WelcomeNext,WelcomeBack,Skip,Accent,Theme,TestGlass,
    SetTrack,AddSub,AddAudio,Output,RefreshDevices,SyncSub,SyncAudio,Preferences,EnableSub,SubtitleMode,
    QueueItem,Remove,Drag,Sort,ClearQueue,Mark,AddMark,RemoveMark,Chapter,Favorite,SavePlaylist,LoadPlaylist,
    SideNav,SideItem,SideRemove,SideAdd,SideExpand,SideBack,SideNext,SideView,SideSort,SideSearch,MiniPlay,MiniClose,MiniSeek,
    PopupCommand,Confirm,Cancel,ResetSettings,ClearHistory,ClearBookmarks,ClearLibrary,Snapshot,Info,OpenHelp,
    Preset,ChoosePreset,EqBand,ResetVideo,ResetAudio,ResetSubs,JumpTo,TogglePin,MiniMode,Repeat,Shuffle,
    Source,Destination,Format,Export,CancelExport,CaptureStart,CaptureEnd,CreatePlaylist,EditKey,ResetKeys,Done,Action,About,Reload,
    StartMatch,ApproveMatch,IntervalA,IntervalB,IntervalClear,OpenInQueue,SetSleep,ChooseSleep,ResetAppearance,LoadNamed,SetRoot
};
using A=Act;
struct Key {
    A a=A::None;int i=0,j=0;
    constexpr Key()=default;
    constexpr Key(A action,int index=0,int value=0):a(action),i(index),j(value){}
    bool operator==(const Key&)const=default;
    explicit operator bool()const{return a!=A::None;}
};
struct Hit {
    Box b;Key key;wstring hint;bool keyboard=true;
};
struct ScrollArea {
    Box box{},bar{};float pos=0,limit=0;
    bool visible=false;
    void set(float value){pos=clamp(value,0.f,limit);}
    void makeVisible(float y,float height) {
        if(y<pos)set(y);else if(y+height>pos+box.h)set(y+height-box.h);
    }
};
struct Input {
    wstring text;
    int pos=0,anchor=0;float offset=0;
    int size()const{return int(text.size());}
    int first()const{return min(pos,anchor);}int last()const{return max(pos,anchor);}
    bool selected()const{return pos!=anchor;}
    void assign(wstring value,bool select=false){
        text=std::move(value);pos=size();anchor=select?0:pos;offset=0;
    }
    void selectAll(){anchor=0;pos=size();}
    void move(int i,bool shift){pos=clamp(i,0,size());if(!shift)anchor=pos;}
    void replace(wstring value,bool multi=false){
        std::erase_if(value,[&](wchar_t c){return c<32&&(!multi||c!=L'\n');});
        if(value.size()>32760)value.resize(32760);
        if(size()+int(value.size())-(last()-first())>32760)return;
        int a=first();text.replace(a,last()-a,value);move(a+int(value.size()),false);
    }
    int step(int direction,bool word=false)const {
        int n=pos;
        if(direction<0){
            if(word)while(n>0&&iswspace(text[n-1]))--n;
            if(word)while(n>0&&!iswspace(text[n-1]))--n;
            else if(n>0)--n;
            if(n>0&&n<size()&&IS_LOW_SURROGATE(text[n]))--n;
        }else{
            if(word)while(n<size()&&!iswspace(text[n]))++n;
            if(word)while(n<size()&&iswspace(text[n]))++n;
            else if(n<size())++n;
            if(n<size()&&IS_LOW_SURROGATE(text[n]))++n;
        }
        return n;
    }
    bool key(HWND wnd,int vk,bool ctrl,bool shift,bool multi=false) {
        if(ctrl){
            if(vk=='A'){selectAll();return true;}
            if(vk=='C'||vk=='X'){
                if(selected()){clipWrite(wnd,text.substr(first(),last()-first()));if(vk=='X')replace({});}return true;
            }
            if(vk=='V'){auto str=clipRead(wnd);if(!str.empty())replace(str,multi);return true;}
        }
        switch(vk){
            case VK_HOME:move(0,shift);return true;
            case VK_END:move(size(),shift);return true;
            case VK_LEFT:case VK_RIGHT:{
                int d=vk==VK_LEFT?-1:1;
                move(selected()&&!shift?(d<0?first():last()):step(d,ctrl),shift);return true;
            }
            case VK_BACK:case VK_DELETE:
                if(!selected())move(step(vk==VK_BACK?-1:1,ctrl),true);
                replace({});return true;
        }
        return false;
    }
};
struct Option {
    wstring label;Key command;bool checked=false;wstring detail;
    Option(wstring text,Key key,bool mark=false,wstring extra={}):label(std::move(text)),command(key),checked(mark),detail(std::move(extra)){}
};
struct Choice {
    Box anchor{},bounds{};vector<Option> options;
    bool beside=false;int current=-1;
    glass::Motion motion;
    bool shown()const{return !options.empty();}
    void clear(){options.clear();motion.direct(0);current=-1;}
};
struct Thumb {
    ComPtr<ID2D1Bitmap> bmp;
    i64 duration=-1;unsigned w=0,h=0;bool asked=false,imageAsked=false;
    double used=0;
};
struct Binding {
    int code=0;bool ctrl=false,shift=false,alt=false;
    bool operator==(const Binding&) const=default;
    int pack()const{return code|(ctrl?256:0)|(shift?512:0)|(alt?1024:0);}
    static Binding unpack(int n){return {n&255,bool(n&256),bool(n&512),bool(n&1024)};}
    wstring label()const{
        if(!code)return L"-";
        wstring s=ctrl?L"Ctrl + ":L"";
        if(shift)s+=L"Shift + ";if(alt)s+=L"Alt + ";
        switch(code){
            case VK_SPACE:return s+tr(L"Space");case VK_LEFT:return s+L"←";case VK_RIGHT:return s+L"→";
            case VK_UP:return s+L"↑";case VK_DOWN:return s+L"↓";case VK_ESCAPE:return s+L"Esc";
            case VK_RETURN:return s+L"Enter";case VK_OEM_COMMA:return s+L",";case VK_OEM_PERIOD:return s+L".";
            case VK_OEM_PLUS:return s+L"=";case VK_OEM_MINUS:return s+L"-";
        }
        if((code>='A'&&code<='Z')||(code>='0'&&code<='9'))return s+wchar_t(code);
        wchar_t result[70]{};auto scan=MapVirtualKeyW(code,MAPVK_VK_TO_VSC);
        if(GetKeyNameTextW((LONG)(scan<<16),result,70)>0)return s+result;
        return s+to_wstring(code);
    }
};
struct Shortcut {
    wstring group,name;Binding key;Key command;
};
struct Match {
    int index;wstring subtitle;bool enabled=true;
};
struct Prompt {
    wstring title,message,detail,accept;
    Key yes;Panel back=Panel::None;
};
struct Presentation {
    Panel panel=Panel::None;
    int tab=0;
    Box anchor{},rect{},transitionRect{};
    glass::Motion motion,fade;
    bool closing=false;
};
inline float toward(float t){return smooth(sat(t));}
inline bool systemLight() {
    DWORD v=0,len=sizeof(v);
    return RegGetValueW(HKEY_CURRENT_USER,L"Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize",L"AppsUseLightTheme",RRF_RT_REG_DWORD,nullptr,&v,&len)==ERROR_SUCCESS&&v>0;
}
inline bool systemMotion(){
    BOOL value=TRUE;SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION,0,&value,0);return value!=FALSE;
}
inline bool isModal(Panel p){return p!=Panel::None&&p!=Panel::Menu&&p!=Panel::Queue&&p!=Panel::Quick&&p!=Panel::Tracks;}
inline wstring categoryName(FileType type){
    switch(type){
        case FileType::Directory:return L"Folder";case FileType::Sound:return tr(L"Audio");case FileType::Video:return tr(L"Movie");
        case FileType::Subtitle:return tr(L"Subtitles");case FileType::Playlist:return tr(L"Playlist");default:return tr(L"File");
    }
}
