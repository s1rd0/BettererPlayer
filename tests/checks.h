#pragma once
#include "../src/player.h"

struct CheckSuite {
    Player& p;fs::path out,file;std::ofstream log;
    int passed=0,failed=0;
    CheckSuite(Player& app,const fs::path& dir,const fs::path& sample):p(app),out(dir),file(sample),log(dir/L"checks.txt"){log<<std::unitbuf;}
    bool expect(bool yes,string msg){
        if(!yes)failed++;else passed++;
        log<<(yes?"PASS  ":"FAIL  ")<<msg<<"\n";return yes;
    }
    void pump(){
        p.now=ticks();p.poll();
        if(auto result=p.folders.poll())p.browser.receive(std::move(*result),p.input(Field::Filter).text);
        if(auto result=p.libraryReader.poll())p.readDirectory(std::move(*result));
        p.pollThumbnails();
        if(p.engine.frames->pending||p.animating)p.render();
    }
    template<typename Fn> bool until(Fn test,int timeout=3000){
        auto start=ticks();
        do {
            pump();if(test())return true;
            std::this_thread::sleep_for(std::chrono::milliseconds(8));
        }while(ticks()-start<timeout);
        return false;
    }
    void settle(){
        p.now=ticks();p.ui.motion.direct(p.ui.motion.end);p.tabMotion.direct(1);p.sideMotion.direct(p.sideMotion.end);
        p.choice.motion.direct(1);p.testMotion.direct(1);p.libraryMotion.direct(1);p.barsMotion.direct(p.barsMotion.end);
        p.lastHot={};p.hot={};p.mx=p.my=-100;p.focus={};p.message.clear();p.keyboard=false;
        p.render();
    }
    void snap(wstring name) {p.render();p.graphics().png(out/(name+L".png"));}
    bool click(Key key,bool finish=true,bool ctrl=false,bool shift=false){
        p.render();auto box=p.findBox(key);
        if(!box.valid()){log<<"missing target "<<int(key.a)<<" "<<key.i<<" "<<key.j<<"\n";return false;}
        auto x=box.cx(),y=box.cy();
        p.mouseMove(x,y);p.render();
        auto h=p.findHit(x,y);
        if(h.key!=key){log<<"occluded target "<<int(key.a)<<" by "<<int(h.key.a)<<"\n";return false;}
        p.mouseDown(x,y,ctrl,shift);p.mouseUp(x,y,ctrl,shift);
        if(finish)settle();
        return true;
    }
    void clean(){
        p.sideOpen=p.expanded=false;p.sideMotion.direct(0);p.hidePanel(true);p.stopPlayback(false);
        p.queue.clear();p.prefs.reset();p.prefs.set(P::welcome,1);p.homeDir=p.knownVideo=file.parent_path();
        p.resize(1280,720,1);settle();
    }
    void configuration(){
        auto dir=out/L"roundtrip";
        fs::create_directories(dir);
        expect(p.engine.api.indexed&&fs::equivalent(p.engine.api.directory,modulePath().parent_path()/L"runtime"),
               "prebuilt index from the app-local engine");
        Settings s;s.dir=dir;
        s.set(P::language,language::English);
        s.set(P::speed,146);s.set(P::glassPower,135);s.set(P::motionTime,150);s.eq[9]=-65;
        s.set(P::recent,1);s.set(P::resume,1);s.set(P::restoreQueue,1);
        auto path=file.wstring();s.addRecent(path);s.addRecent(L"https://invalid.test/example");s.session={path,L"https://invalid.test/example"};
        s.resume[path]=12600;s.favorites={path};
        expect(s.save(),"atomic settings write");
        Settings restored;expect(restored.load(dir)&&restored[P::glassPower]==135&&restored[P::motionTime]==150&&restored.eq[9]==-65,"preferences round trip");
        expect(restored[P::language]==language::English,"language preference round trip");
        expect(restored.recent==vector<wstring>{path}&&restored.session==vector<wstring>{path}&&restored.resume[path]==12600,"URLs excluded from history and restore");
        restored.set(P::recent,0);restored.set(P::restoreQueue,0);restored.set(P::resume,0);restored.save();
        Settings cleared;expect(cleared.load(dir)&&cleared.recent.empty()&&cleared.session.empty()&&cleared.resume.empty(),"privacy switches remove history");
        Input field;field.assign(L"Żółć \U0001F3AC próbka");field.move(7,false);field.key(nullptr,VK_BACK,false,false);
        expect(field.text==L"Żółć  próbka"&&field.pos==5,"Unicode editing across surrogate pairs");
        field.selectAll();field.replace(L"ścieżka z odstępem");expect(field.text==L"ścieżka z odstępem","edit selection replacement");
        expect(streamURL(L"https://host/video")&&!streamURL(L"file:///private")&&!streamURL(L"vlc://quit")&&!streamURL(L"http://in\n:sout="),"stream input validation");
        auto playlist=dir/L"Próba 1.m3u8";
        vector<wstring> songs={path,path};
        expect(saveList(playlist,songs,true)&&importList(playlist)==songs,"UTF-8 M3U8 round trip");
        expect(!saveList(playlist,{path})&&importList(playlist)==songs,"save refuses an unconfirmed overwrite");
        auto pls=dir/L"Unicode.pls";writeAtomic(pls,"[playlist]\r\nFile1="+utf8(path)+"\r\nTitle1=sample\r\n");
        expect(importList(pls)==vector<wstring>{path},"PLS import");
        expect(decodeFileURL(L"file:///C:/Pr%C3%B3ba/%C5%81%C3%B3d%C5%BA%20%231%25.mp4")==L"C:\\Próba\\Łódź #1%.mp4","UTF-8 file URLs with diacritics and escaped delimiters");
        auto xspf=dir/L"Unicode.xspf";
        auto uri=p.engine.api.v_media_new_path(p.engine.vlc,utf8(path).c_str());
        if(uri){
            auto address=p.engine.api.take(p.engine.api.v_media_get_mrl(uri));p.engine.api.v_media_release(uri);
            writeAtomic(xspf,"<playlist><trackList><track><location>"+utf8(address)+"</location></track></trackList></playlist>");
            expect(importList(xspf)==vector<wstring>{path},"XSPF file URI import");
        }
        Queue q;q.add({L"track10",L"track2",L"track1"});q.index=1;auto id=q.id();q.sort(false);
        expect(q.items[0].name==L"track1"&&q.id()==id,"natural sort preserves current ID");
        q.move(1,2);expect(q.index==2&&q.id()==id,"drag reorder preserves playing ID");
        q.erase(0);expect(q.index==1&&q.id()==id,"remove preceding item preserves playing ID");
        expect(q.next(1,s,true)==-1,"stop at end");s.set(P::repeat,1);expect(q.next(1,s,true)==0,"repeat all");
        s.set(P::repeat,2);expect(q.next(1,s,true)==1,"repeat one");
        q.setDuration(0,6000);q.setDuration(1,3200);q.setDuration(1,3200);
        expect(q.totalDuration==9200&&q.knownCount==2,"idempotent queue duration updates");
        q.setDuration(1,4000);q.move(1,0);q.erase(0);
        expect(q.totalDuration==6000&&q.knownCount==1&&q.items[0].duration==6000,"duration after update, reorder and removal");
        q.clear();q.add({L"single"});q.setDuration(2,42);
        expect(q.totalDuration==0&&!q.knownCount,"clear queue and ignore invalid duration targets");
        q.clear();q.add({L"Film.mp4",L"Film 2.MKV",L"Film3.mp4",L"FILM.mp4",L"https://example.test/Film.mp4"});
        auto matched=matchSubtitles(q,{L"film.pl.srt",L"Film 2_EN.ass",L"Film30.srt",L"Film.srt"});
        expect(matched==vector<int>{0,1,-1,0,-1},"subtitle index handles language suffixes, duplicates and ambiguous prefixes");
        auto folder=dir/L"Browse";
        fs::create_directories(folder/L"Nested");
        std::ofstream(folder/L"clip10.mp4")<<"data";
        std::ofstream(folder/L"clip2.mp4")<<"2";
        std::ofstream(folder/L"clip2.pl.srt")<<"captions";
        std::ofstream(folder/L"Nested"/L"clip1.flac")<<"1";
        Listing request;request.dir=folder;request.mediaOnly=true;
        auto found=enumerate(request);
        expect(found.files.size()==2&&found.files[0].name==L"clip2.mp4"&&found.files[1].bytes==4,"single-pass file listing with sizes and natural order");
        request.recursive=true;found=enumerate(request);
        expect(found.files.size()==3&&found.files.front().type==FileType::Sound,"recursive folder import filters subtitles");
        expect(enumerate(request,[]{return true;}).files.empty(),"cancel superseded folder scan");
        for(float scale:{1.f,1.25f,1.5f,2.f}){
            bool valid=true;
            for(int i=0;i<=100;i++){
                auto m=glass::lens({1110,630,30,30},{860,122,400,524},10,i*.01f,scale,{0,0,1280*scale,720*scale},0xd37918);
                valid&=m.reach.valid()&&m.drop.valid()&&m.reach.x>=0&&m.reach.r()<=1280*scale&&m.fill>=0&&m.fill<=1&&std::isfinite(m.heat);
                if(i==100)valid&=m.settle>=.999f&&std::abs(m.drop.w-400*scale)<.01f;
            }
            expect(valid,"ShockGlass lens 0..100% DPI "+std::to_string(int(scale*100)));
        }
    }
    void navigation(){
        clean();p.show(Panel::Onboard);settle();
        expect(click(A::WelcomeNext)&&p.onboarding==1,"welcome next");
        expect(click({A::Theme,1})&&p.light(),"light theme");
        expect(click({A::Accent,4})&&p.accent==accents[4],"accent color changes");
        expect(click(A::WelcomeBack)&&p.onboarding==0,"welcome back");
        expect(click(A::Skip)&&p.ui.panel==Panel::None,"skip onboarding");
        snap(L"light");p.prefs.reset();p.syncPalette();
        expect(click(A::ToggleMenu,false)&&p.ui.panel==Panel::Menu,"three-dot button opens menu");
        auto initial=p.ui.motion.start;
        p.now=initial+140;p.render();auto before=p.ui.motion.at(p.now);
        p.togglePopup(Panel::Menu,p.menuRoot);
        expect(p.ui.closing&&std::abs(p.ui.motion.at(p.now)-before)<.002f,"reverse close is continuous");
        p.now+=35;auto mid=p.ui.motion.at(p.now);p.togglePopup(Panel::Menu,p.menuRoot);
        expect(!p.ui.closing&&std::abs(p.ui.motion.at(p.now)-mid)<.002f,"reverse reopen is continuous");
        settle();
        expect(click({A::Preferences,int(Page::General)})&&p.ui.panel==Panel::Prefs,"menu to preferences");
        auto original=p.keys.front().key;
        auto initialCount=p.keys.size();
        p.keys.front().key={'J',true,true};
        auto lang=[&](int code,const wchar_t* page,const wchar_t* open){
            bool selected=click({A::Select,int(P::language)})&&click({A::Pick,code});
            return selected&&p.prefs[P::language]==code&&p.pageTitle(Page::General)==page&&p.keys.front().name==open;
        };
        expect(lang(language::Polish,L"Ogólne",L"Otwórz plik"),"switch interface and shortcut names to Polish");
        expect(lang(language::English,L"General",L"Open file"),"switch interface and shortcut names to English");
        expect(p.keys.size()==initialCount&&p.keys.front().key==Binding{'J',true,true},"keep unsaved shortcuts across language changes");
        p.keys.front().key=original;
        p.changeSetting(P::language,p.graphics().software?language::Polish:language::English);
        settle();
        expect(click({A::SettingsPage,int(Page::Glass)},false),"preferences page click");
        p.now=p.tabMotion.start+185;p.render();expect(p.animating&&p.graphics().retainedPage,"page lens retained on GPU");
        snap(L"page-lens");settle();
        expect(click(A::TestGlass,false)&&p.testMotion.running(p.now),"test lens button");
        p.now=p.testMotion.start+173;snap(L"test-lens");settle();
        expect(click({A::Select,int(P::motion)})&&p.choice.shown(),"animation dropdown");
        expect(click({A::Pick,0})&&!p.motion()&&!p.choice.shown(),"reduced motion preference");
        p.hidePanel();expect(p.ui.panel==Panel::None,"instant close without motion");
        p.prefs.set(P::motion,2);
        p.keyDown('P',true,false,false);settle();expect(p.ui.panel==Panel::Prefs,"Ctrl+P");
        p.keyDown('F',true,false,false);for(wchar_t c:lower(tr(L"Delay")))p.typeChar(c);
        settle();expect(p.findBox({A::Adjust,int(P::subDelay),50}).valid(),"localized preference search");
        p.cancelCurrent();settle();
        expect(click(A::Gear)&&p.ui.panel==Panel::Quick,"gear opens quick settings");
        expect(click({A::Tab,3})&&p.ui.tab==3,"quick subtitles tab");
        expect(click(A::Gear)&&p.ui.panel==Panel::None,"gear closes while on another tab");
        click(A::Gear);click({A::Tab,3});
        expect(click({A::Preferences,int(Page::Subs)})&&p.page==Page::Subs,"quick to full subtitles");
        p.cancelCurrent();settle();
        expect(click(A::ToggleMenu)&&click(A::Hotkeys)&&p.ui.panel==Panel::Help,"shortcut list via menu");
        expect(click({A::EditKey,0}),"record shortcut");
        p.keyDown('L',true,false,false);expect(p.recordingKey==0,"shortcut collision rejected");
        p.keyDown('O',true,true,false);expect(p.recordingKey==-1&&p.keys[0].key.shift,"modified shortcut accepted");
        p.keys=p.defaultKeys;p.hidePanel(true);settle();
        expect(click(A::Sidebar)&&p.sideOpen,"sidebar toggle");
        expect(click(A::SideExpand,false)&&p.expanded&&p.libraryMotion.running(p.now),"library expansion uses ShockGlass");
        p.now+=165;p.render();expect(p.animating&&p.graphics().retainedPage,"library draws retained transition");settle();
        expect(click({A::SideNav,int(Nav::Lists)}),"playlists nav");
        expect(click({A::Show,int(Panel::Playlist)})&&p.ui.panel==Panel::Playlist,"new playlist");
        p.hidePanel(true);p.toggleSide(false);p.expanded=false;settle();
    }
    void media(){
        clean();
        expect(click(A::Folder)&&p.ui.panel==Panel::Browse,"folder button opens custom picker");
        expect(until([&]{return !p.browser.pending;}),"directory worker returns");
        settle();
        p.keyDown('F',true,false,false);
        for(auto pair:std::array<std::pair<int,wchar_t>,3>{{{'A',L'ą'},{'C',L'ć'},{'L',L'ł'}}}){
            p.keyDown(pair.first,true,false,true);p.typeChar(pair.second);
        }
        expect(p.edit==Field::Filter&&p.input(Field::Filter).text==L"ąćł","Polish AltGr letters do not trigger shortcut keys");
        p.input(Field::Filter).assign(L"");p.edited(Field::Filter);p.keyDown('L',true,false,false);
        expect(p.edit==Field::Path&&p.input(Field::Path).text==file.parent_path().wstring(),"Ctrl+L selects the full folder path");
        p.keyDown(VK_ESCAPE,false,false,false);settle();
        expect(p.ui.panel==Panel::Browse&&p.edit==Field::None&&p.browser.trail.size()==1&&p.browser.trail.front().first==tr(L"Videos"),"Escape returns to the folder breadcrumbs");
        int idx=-1;
        for(int i=0;i<int(p.browser.visible.size());++i)if(p.browser.files[p.browser.visible[i]].path==file)idx=i;
        if(!expect(idx>=0,"target file listed"))return;
        expect(click({A::File,idx})&&p.browser.selected.size()==1,"select file");
        if(p.browser.visible.size()>2)expect(click({A::File,idx?0:1},true,true)&&p.browser.selected.size()==2,"Ctrl multi-select");
        click({A::File,idx});expect(click(A::Accept)&&p.ui.panel==Panel::None,"open picker selection");
        if(!expect(until([&]{return p.running&&p.position>500&&p.graphics().frame.Get();},6000),"media decodes with a visible frame"))return;
        expect(p.queue.count()==1&&p.duration>5000&&p.info.w>0,"duration, dimensions, and queue");
        expect(click(A::Play)&&until([&]{return p.engine.state()==libvlc_Paused;}),"pause via play control");
        p.updateMedia();settle();
        expect(click(A::Subtitles)&&p.ui.panel==Panel::Tracks&&p.ui.tab==2,"captions anchored popup");
        expect(p.ui.rect.r()<p.W&&p.ui.rect.b()<=p.bottomBox.y-15,"captions fit above control bar");
        int subId=-1;
        for(auto& row:p.tracks[0])if(row.id>=0){subId=row.id;break;}
        if(subId>=0){
            if(file.filename()==L"A Lake at Sunset.mp4"){
                auto subFiles=p.engine.externalFiles(TrackKind::Sub);
                auto& subRows=p.tracks[0];
                expect(subFiles.size()==2&&subRows.size()==3&&subRows[1].name==L"A Lake at Sunset.srt"&&subRows[2].name==L"A Lake at Sunset.pl.srt","automatic subtitle filenames");
                if(subFiles.size()==2&&subRows.size()==3){
                    const int english=subRows[2].id;
                    p.applySub(subFiles[1]);
                    expect(until([&]{return p.engine.selected(TrackKind::Sub)==english;})&&p.engine.externalFiles(TrackKind::Sub).size()==2,"reopening a detected SRT selects it without duplication");
                }
            }
            expect(click({A::SetTrack,int(TrackKind::Sub),-1})&&until([&]{return p.engine.selected(TrackKind::Sub)<0;}),"subtitle disable by ID");
            expect(click({A::SetTrack,int(TrackKind::Sub),subId})&&until([&]{return p.engine.selected(TrackKind::Sub)==subId;}),"subtitle selection by ID");
        }
        expect(click({A::Adjust,int(P::subDelay),50})&&p.engine.api.v_video_get_spu_delay(p.engine.mp)==50000,"caption delay button");
        expect(click({A::Tab,1})&&p.ui.tab==1,"switch to audio without closing");
        expect(click({A::Tab,0})&&p.ui.tab==0,"switch to video without closing");
        click({A::Tab,2});
        expect(click(A::AddSub)&&p.ui.panel==Panel::Browse&&p.browser.purpose==Purpose::Subtitle,"add external subtitle via chooser");
        expect(until([&]{return !p.browser.pending;}),"subtitle listing ready");
        bool subOnly=true;for(auto& it:p.browser.files)subOnly&=it.type==FileType::Directory||it.type==FileType::Subtitle;
        expect(subOnly,"chooser applies subtitle filter");
        p.cancelCurrent();settle();
        expect(p.ui.panel==Panel::Tracks&&p.ui.tab==2,"return to previous panel on Escape");
        int cycles=0;
        for(int i=0;i<30;i++){
            click(A::Subtitles,false);p.now+=27+i*3;p.render();
            click(A::Subtitles,false);p.now+=37;p.render();if(p.ui.panel==Panel::Tracks&&!p.ui.closing)++cycles;
        }
        expect(cycles==30,"30 rapid open/close reversals");
        p.hidePanel(true);settle();
        Box slider=p.seekBox;
        p.mouseMove(slider.x+slider.w*.60f,slider.cy());
        expect(until([&]{return p.hoverPicture.bmp.Get()!=nullptr;},4000),"seek preview decoded independently of current video");
        p.mouseDown(slider.x+slider.w*.60f,slider.cy());p.mouseMove(slider.x+slider.w*.37f,slider.cy());p.mouseUp(p.mx,p.my);
        expect(until([&]{return std::abs(p.engine.position()-p.duration*.37)<310;}),"seek while paused");
        p.addMark();expect(p.current()&&p.current()->marks.size()==1,"create bookmark");
        p.setInterval(false);p.seekTo(p.displayTime+700);p.setInterval(true);expect(p.bTime>p.aTime&&p.aTime>=0,"A-B interval selection");
        p.aTime=p.bTime=-1;
        p.keyDown('H',false,false,false);expect(p.prefs[P::subDelay]==100,"H subtitle shortcut");
        p.keyDown('G',false,false,false);expect(p.prefs[P::subDelay]==50,"G subtitle shortcut");
        p.keyDown('M',false,false,false);expect(p.prefs[P::mute],"mute hotkey");
        auto vb=p.findBox(A::Volume);
        p.mouseDown(vb.x+44,vb.cy());p.mouseUp(vb.x+44,vb.cy());
        expect(p.prefs[P::volume]>=47&&p.prefs[P::volume]<=51&&!p.prefs[P::mute],"volume slider unmutes");
        p.changeSetting(P::speed,125);
        expect(std::abs(p.engine.api.v_media_player_get_rate(p.engine.mp)-1.25f)<.01f,"speed control reaches libVLC");
        p.changeSetting(P::speed,100);
        expect(p.saveSnapshot(out/L"snapshot.png",true)&&fs::file_size(out/L"snapshot.png")>4096,"video-only PNG export");
        expect(!p.saveSnapshot(out/L"snapshot.png",false),"snapshot refuses accidental overwrite");
        Listing list;list.dir=file.parent_path();list.mediaOnly=true;
        for(auto& f:enumerate(list).files)if(f.path!=file)p.queue.add({f.path.wstring()});
        expect(click(A::Queue)&&p.ui.panel==Panel::Queue,"queue button");
        auto timeOut=until([&]{p.render();return p.queue.items.size()<2||p.queue.items[1].duration>0;},3000);
        expect(timeOut,"background durations loaded");
        if(p.queue.count()>2){
            auto a=p.findBox({A::Drag,0}),b=p.findBox({A::Drag,2});auto active=p.queue.id();
            p.mouseDown(a.cx(),a.cy());p.mouseMove(b.cx(),b.cy());p.mouseUp(b.cx(),b.cy());settle();
            expect(p.queue.index==2&&p.queue.id()==active,"reorder in queue via drag handle");
            expect(click(A::Sort)&&p.queue.id()==active,"sort from UI maintains active file");
        }
        expect(click({A::Tab,1})&&p.findBox({A::Mark,0}).valid(),"queue bookmarks tab");
        expect(click({A::Tab,2})&&p.ui.tab==2,"chapters tab");
        expect(click(A::Queue)&&p.ui.panel==Panel::None,"queue button closes chapters");
        p.hidePanel(true);p.nav=Nav::Home;p.toggleSide(true);p.expanded=true;p.grid=true;settle();
        auto loaded=until([&]{
            bool all=true;for(auto& path:p.sideItems)all&=p.cache.contains(path)&&p.cache.at(path).bmp.Get()!=nullptr;
            return all;
        },6500);
        expect(loaded&&!p.sideItems.empty(),"miniatures decoded on silent secondary player");
        settle();snap(L"gallery");
        p.toggleSide(false);p.expanded=false;settle();
        if(p.queue.count()>1){
            auto old=p.queue.index;
            expect(click(A::Next)&&until([&]{return p.running&&p.position>0;}),"next file with playback");
            expect(old!=p.queue.index,"queue advances");
            p.changeSetting(P::repeat,1);int expected=(p.queue.index+1)%p.queue.count();
            p.seekTo(p.duration-390);
            expect(until([&]{return p.queue.index==expected&&p.running;},5000),"auto-advance after natural end");
        }
        p.stopPlayback();expect(!p.active()&&!p.graphics().frame,"stop releases frame");
    }
    void extraMedia(){
        auto stress=file.parent_path().parent_path()/L"stress";
        auto chapterFile=stress/L"Rozdziały filmu.mkv",audioFile=stress/L"Próba audio.wav";
        if(!fs::is_regular_file(chapterFile)||!fs::is_regular_file(audioFile))return;
        clean();p.loadPaths({chapterFile.wstring()},false,true);
        if(expect(until([&]{return p.running&&p.position>350&&p.graphics().frame;}),"open Matroska")){
            expect(click(A::Queue)&&click({A::Tab,2})&&p.chapters.size()==3,"chapter list from Matroska");
            if(p.chapters.size()==3){
                expect(p.chapters[1].name==L"W górach"&&p.chapters[2].start==8000,"chapter times and names");
                expect(click({A::Chapter,1})&&until([&]{return p.engine.chapter()==1&&p.engine.position()>=3900;}),"chapter jump");
                settle();snap(L"chapters");
            }
            p.hidePanel(true);settle();
            expect(click(A::Subtitles)&&p.tracks[0].size()==3&&p.tracks[0][1].external.empty(),"embedded subtitle tracks");
            if(p.tracks[0].size()>2){
                auto id=p.tracks[0][2].id;
                expect(click({A::SetTrack,int(TrackKind::Sub),id})&&until([&]{return p.engine.selected(TrackKind::Sub)==id;}),"embedded subtitle switch");
            }
            expect(click(A::Sound)&&p.tracks[1].size()==3,"two audio tracks");
            if(p.tracks[1].size()>2){
                auto id=p.tracks[1][2].id;
                expect(click({A::SetTrack,int(TrackKind::Audio),id})&&until([&]{return p.engine.selected(TrackKind::Audio)==id;}),"audio track switch");
            }
        }
        p.hidePanel(true);p.loadPaths({audioFile.wstring()},false,true);
        expect(until([&]{return p.running&&p.position>380&&p.info.channels==2;})&&!p.graphics().frame,"audio only after video with no stale frame");
        settle();snap(L"wave");
        p.loadPaths({(out/L"no-such-file.mp4").wstring()},false,true);
        expect(until([&]{return p.error&&!p.active();},4500),"missing file ends with an error");
        p.loadPaths({file.wstring()},false,true);
        expect(until([&]{return p.running&&p.graphics().frame&&p.position>0;}),"next file recovers after error");
        p.stopPlayback();
    }
    void sizes(){
        clean();
        for(auto [width,height,scale]:std::initializer_list<std::tuple<int,int,float>>{
            {640,420,1.f},{800,500,1.f},{1280,720,1.f},{1920,1080,1.25f},{2560,1440,1.5f}}){
            p.hidePanel(true);p.resize(width,height,scale);settle();
            bool valid=true;
            for(auto panel:{Panel::Menu,Panel::Queue,Panel::Tracks,Panel::Quick,Panel::Prefs,Panel::Network,Panel::About,
                Panel::Help,Panel::Disc,Panel::Info,Panel::Onboard,Panel::Browse,Panel::Capture,Panel::Convert,Panel::Playlist}){
                p.show(panel,{},panel==Panel::Tracks?2:0);settle();
                auto b=p.ui.rect;
                valid&=b.x>=0&&b.y>=0&&b.r()<p.W+.1f&&b.b()<p.H+.1f;
                for(auto& h:p.hits)valid&=h.b.valid()&&h.b.x>-.1f&&h.b.y>-.1f&&h.b.r()<p.W+.15f&&h.b.b()<p.H+.15f;
                if(width==640&&(panel==Panel::Prefs||panel==Panel::Tracks||panel==Panel::Browse||panel==Panel::Network||panel==Panel::Onboard||panel==Panel::Convert))
                    snap(L"small-"+to_wstring(int(panel)));
            }
            p.show(Panel::Prefs,{},int(Page::Glass));settle();
            if(width==640)snap(L"small-glass");
            expect(valid,"panels and hit boxes within "+std::to_string(width)+"x"+std::to_string(height));
        }
        p.hidePanel(true);p.resize(1280,720,1);
        for(int i=0;i<=int(Page::About);i++){
            p.show(Panel::Prefs,{},i);settle();auto& sc=p.scroll(Scroll::Content);
            if(sc.limit>0)sc.pos=sc.limit;p.render();
            if(i==int(Page::Sound))snap(L"eq");
        }
        expect(p.clips.empty()&&p.hits.size()>8,"all settings categories rendered");
    }
    int run(){
        configuration();navigation();media();extraMedia();sizes();
        log<<"SUMMARY "<<passed<<" passed, "<<failed<<" failed\n";return failed?1:0;
    }
};
