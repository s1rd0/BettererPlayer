// Render a short walkthrough into a BGRA stream. Only this process' own
// Direct3D target is read. No capture of the desktop or other apps is involved.
#include "../src/player.h"
#include <cstdio>
#include <fcntl.h>
#include <io.h>

static int walkthrough(fs::path media,fs::path out){
    constexpr int fps=60, firstVideo=222;
    fs::create_directories(out);
    auto player=std::make_unique<Player>();
    auto& p=*player;p.offscreen=true;
    p.configure(out/L"test-data",true);
    p.prefs.reset();p.prefs.set(P::volume,35);p.prefs.set(P::osd,0);p.prefs.set(P::hints,0);
    p.changeSetting(P::language,language::English);
    p.initialize({});p.resize(1280,720,1);
    p.homeDir=p.knownVideo=fs::absolute(media);
    p.now=ticks();p.render();
    auto action=[&](Key key){
        auto b=p.findBox(key);
        if(!b.valid())throw std::runtime_error("Missing control "+std::to_string(int(key.a)));
        p.mouseMove(b.cx(),b.cy());p.mouseDown(b.cx(),b.cy());p.mouseUp(b.cx(),b.cy());
        p.mouseMove(-100,-100);
    };
    auto poll=[&](){
        if(auto files=p.folders.poll())p.browser.receive(std::move(*files),L"");
        p.pollThumbnails();p.poll();
    };
    std::set<wstring> expected={L"A Lake at Sunset.mp4",L"Dusk.mp4",L"Northern Lights.mp4",L"Sunlit Trail.mp4",L"Valley Wind.mp4"};
    auto origin=ticks(),started=origin;
    for(int i=0;i<960;++i){
        p.now=origin+i*1000./fps;
        poll();
        switch(i){
            case 32:action(A::ToggleMenu);break;
            case 121:action({A::Browse,int(Purpose::Media)});break;
            case 182:{
                std::set<wstring> seen;
                for(auto& row:p.browser.files)seen.insert(row.name);
                if(p.browser.pending||seen!=expected)throw std::runtime_error("Use the test media folder with exactly five generated clips");
                p.keyDown('A',true,false,false);break;
            }
            case firstVideo:{
                action(A::Accept);
                if(p.queue.count()!=5)throw std::runtime_error("Could not load generated playlist");
                auto begin=ticks();
                while(ticks()-begin<4000&&(!p.running||!p.engine.frames->pending)){
                    poll();std::this_thread::sleep_for(std::chrono::milliseconds(4));
                }
                if(!p.running)throw std::runtime_error("Could not play sample");
                for(auto& item:p.queue.items)p.preview(item.path,true);
                started=ticks();break;
            }
            case 282:action(A::Subtitles);break;
            case 372:action({A::Tab,1});break;
            case 421:action({A::Tab,2});break;
            case 462:action(A::Subtitles);break;
            case 489:action(A::Queue);break;
            case 546:if(p.running)action(A::Play);break;
            case 574:action(A::Queue);break;
            case 604:p.keyDown('P',true,false,false);break;
            case 654:action({A::SettingsPage,int(Page::Glass)});break;
            case 704:action(A::TestGlass);break;
            case 757:p.cancelCurrent();break;
            case 787:action(A::Sidebar);break;
            case 830:action(A::SideExpand);break;
            case 868:action(A::SideView);break;
        }
        p.render();
        if(i==159&&p.browser.pending)throw std::runtime_error("Folder enumeration timed out");
        if(i==324&&p.tracks[0].size()<3)throw std::runtime_error("Missing SRT tracks");
        if(i==924&&(!p.grid||!p.expanded||p.sideVisible.size()!=5))throw std::runtime_error("Library not shown");
        auto bytes=p.graphics().readback();
        if(fwrite(bytes.data(),1,bytes.size(),stdout)!=bytes.size())return 4;
        if(i>=firstVideo&&i<546){
            auto delta=started+(i-firstVideo+1)*1000./fps-ticks();
            if(delta>0)std::this_thread::sleep_for(std::chrono::duration<double,std::milli>(delta));
        }
    }
    p.shutdown();return 0;
}
int wmain(int argc,wchar_t**argv){
    if(argc!=3||_setmode(_fileno(stdout),_O_BINARY)<0)return 2;
    CoInitializeEx(nullptr,COINIT_APARTMENTTHREADED);
    SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32|LOAD_LIBRARY_SEARCH_USER_DIRS);
    int status=1;
    try{status=walkthrough(argv[1],argv[2]);}
    catch(std::exception& e){fprintf(stderr,"Preview: %s\n",e.what());}
    CoUninitialize();return status;
}
