#pragma once
#include "ui.h"
#include "tools.h"

// Window state lives on the UI thread. Only mailbox objects cross into worker threads.
struct Player {
    HWND wnd=nullptr;
    Settings prefs;
    Engine engine;
    std::unique_ptr<Renderer> output;
    Renderer& graphics(){return *output;}
    FolderReader folders,libraryReader;
    Thumbnails thumbs;
    std::unordered_map<wstring,Thumb> cache;
    Thumb hoverPicture;int hoverMs=-1,requestedMs=-1;
    double hoverAt=0;
    Queue queue;
    Browser browser;
    MediaInfo info;
    std::array<vector<Track>,3> tracks;
    vector<Chapter> chapters;
    int selected[3]{-1,-1,-1};
    int pendingSub=-2;
    string device;
    bool trackDirty=true,metadataPending=false,initialized=false,ending=false,ready=false;
    bool minimizedPause=false,testing=false,offscreen=false,visible=false,warp=false;
    bool fullscreen=false,mini=false,alwaysOnTop=false;
    WINDOWPLACEMENT savedPlacement{sizeof(WINDOWPLACEMENT)};
    RECT miniRestore{};
    LONG_PTR savedStyle=0;
    bool systemAllowsMotion=true,systemUsesLight=false;
    bool running=false,paused=false,opening=false,error=false,stopped=true;
    libvlc_state_t lastState=libvlc_NothingSpecial;
    i64 position=0,duration=0,displayTime=0,pendingSeek=-1,seekAfterPlay=-1,aTime=-1,bTime=-1;
    double seekUntil=0,openTime=0,lastTrackUpdate=0,lastPoll=0,nextTick=0,lastActivity=0,sleepUntil=0;
    bool pauseAfterPlay=false;
    double seekStep=0;
    vector<wstring> deferredSubs,deferredAudio;
    vector<fs::path> optical;
    int drive=0,discMode=0;
    fs::path homeDir,knownVideo,knownMusic;
    Box lastSidebar{},lastSection{};
    bool barHidden=false;
    Presentation ui;
    Choice choice;
    Prompt prompt;
    Panel backPanel=Panel::None;
    int backTab=0;
    Box backAnchor{};
    Page page=Page::General;
    bool section=false;
    int eqPreset=-1;
    int chosenPreset=-1;
    int onboarding=0;
    wstring message,errorDetail;
    double messageStart=0,messageEnd=0;
    bool messageImportant=false;
    std::array<ScrollArea,(size_t)Scroll::Count> scrolls{};
    std::array<Input,(size_t)Field::Count> edits{};
    Field edit=Field::None;
    Box editBox{};
    double blink=0;
    vector<Shortcut> keys,defaultKeys;
    int recordingKey=-1;
    vector<Hit> hits;
    float W=0,H=0,dpi=1,systemDpi=1;
    float mx=-100,my=-100,downX=0,downY=0;
    Box clipBox{},videoBox{},seekBox{},topBox{},bottomBox{},contentBox{},sideBox{},sideContent{},popupBox{},menuRoot{},tracksRoot{},gearRoot{},queueRoot{};
    vector<Box> clips;
    Key hot{},lastHot{},focus{};
    Hit pressed{};
    bool dragging=false,mouseInside=false,keyboard=false,dragOver=false;
    float scrollGrab=0;
    int dragTarget=-1;
    double now=0,hotAt=0,tipAt=0,clickDeadline=0,lastRender=0,saveAt=0;
    Color accent=0xd37918;
    bool rendering=false,animating=false,framePosted=false;
    int layers=0;
    bool disableHits=false;
    bool sideOpen=false,expanded=false,grid=false,sideDesc=false,sortDesc=false,sideSearch=false;
    Nav nav=Nav::Home;
    vector<wstring> sideItems,networkItems;
    vector<fs::path> savedLists;
    bool sideImported=false;
    float miniY=0;
    int sideCols=1;
    fs::path currentSidePath;
    vector<int> sideVisible;
    int lastNavIndex=0,sideKey=0;
    vector<Nav> navHistory{Nav::Home};
    bool busySide=false;
    int importAction=0;
    fs::path importDir;
    vector<Match> matches;
    vector<wstring> playlistFiles;
    glass::Motion sideMotion,barsMotion,tabMotion,testMotion,libraryMotion;
    Box libraryOrigin{},libraryTarget{};
    Box tabFrom{},tabDest{},testFrom{};
    int previousTab=0;
    float barValue=1;
    bool forceBars=false,compact=false;
    std::array<glass::Motion,(size_t)P::count> toggles;
    std::array<glass::Motion,4> marks;
    vector<std::pair<wstring,fs::path>> places;
    std::mt19937 rng{std::random_device{}()};
    ExportJob exportJob;
    fs::path convertInput,convertOutput;
    int conversion=0;
    int captureMode=0;
    fs::path tempSnapshot,preferredFolder;
    bool shouldSave=false;
    fs::path testFolder;
    unsigned redraws=0;
    Player()=default;
    ~Player(){thumbs.finish();exportJob.stop();}
    Player(const Player&)=delete;
    bool active()const{return running||paused||opening;}
    bool playing()const{return running||opening;}
    bool light()const{return prefs[P::theme]==1||(prefs[P::theme]==2&&systemUsesLight);}
    bool motion()const{return prefs[P::motion]>0&&systemAllowsMotion;}
    bool glassEnabled()const{return motion()&&prefs[P::motion]==2;}
    double ms(double value)const{return motion()?value*prefs[P::motionTime]*.01:0;}
    void invalidate(){if(wnd&&!offscreen)InvalidateRect(wnd,nullptr,FALSE);}
    void dirty(){shouldSave=true;saveAt=now+650;invalidate();}
    Input& input(Field f){return edits[(size_t)f];}
    ScrollArea& scroll(Scroll s){return scrolls[(size_t)s];}
    Box screen()const{return {0,0,W,H};}
    Item* current(){return queue.current();}
    wstring fileTitle()const{
        auto i=queue.current();if(!i)return Title;
        if(!prefs[P::showExt]&&!isURL(i->path))return fs::path(i->path).stem().wstring();
        return i->name;
    }
    void notify(wstring s,bool important=false,double durationMs=2100) {
        if(!prefs[P::osd]&&!important)return;
        message=std::move(s);messageImportant=important;messageStart=now;messageEnd=now+durationMs;invalidate();
    }
    void syncPalette(){
        accent=prefs.accent();
        if(output){auto& g=graphics();g.light=light();g.contrast=bool(prefs[P::contrast]);g.accent=accent;}
    }
    void scheduleSave(){dirty();}
    #include "widgets.inl"
    #include "playback.inl"
    #include "player_view.inl"
    #include "library.inl"
    #include "panels.inl"
    #include "preferences.inl"
    #include "dialogs.inl"
    #include "file_dialog.inl"
    #include "commands.inl"
    #include "events.inl"
    #include "window.inl"
};
