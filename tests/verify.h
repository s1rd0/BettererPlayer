#pragma once
#include "../src/player.h"
#include "checks.h"
inline int verify(Player& p,const fs::path& out,const fs::path &sample) {
    p.changeSetting(P::language,p.graphics().software?language::Polish:language::English);
    std::ofstream log(out/L"test.txt");log<<std::unitbuf;
    log<<"libVLC "<<utf8(p.engine.api.version())<<" "<<(p.graphics().software?"WARP":"D3D11")<<"\n";
    auto render=[&](wstring name){
        p.render();p.graphics().png(out/(name+L".png"));log<<utf8(name)<<" "<<p.hits.size()<<"\n";
    };
    auto panel=[&](wstring name,Panel view,int tab=0){
        p.show(view,{},tab);p.ui.motion.direct(1);render(name);
    };
    p.now=ticks();p.render();p.homeDir=sample.parent_path();p.knownVideo=p.homeDir;
    render(L"player");
    panel(L"menu",Panel::Menu);
    panel(L"tracks",Panel::Tracks,2);
    panel(L"glass",Panel::Prefs,int(Page::Glass));
    panel(L"preferences",Panel::Prefs);
    panel(L"quick",Panel::Quick);
    panel(L"welcome",Panel::Onboard);
    panel(L"welcome2",Panel::Onboard,1);
    p.hidePanel(true);p.browse(Purpose::Media,{},sample.parent_path());
    for(int i=0;i<80&&p.browser.pending;i++){
        if(auto r=p.folders.poll())p.browser.receive(std::move(*r),L"");
        std::this_thread::sleep_for(std::chrono::milliseconds(10));
    }
    p.ui.motion.direct(1);render(L"files");
    p.hidePanel(true);
    if(!sample.empty()){
        p.loadPaths({sample.wstring()},false,true);
        for(int i=0;i<300&&p.position<750;i++){
            p.now=ticks();p.poll();
            if(p.engine.frames->pending)p.render();
            std::this_thread::sleep_for(std::chrono::milliseconds(8));
        }
        log<<"time "<<p.position<<" length "<<p.duration<<" frames "<<p.engine.frames->produced<<" err "<<utf8(p.engine.takeNotice())<<"\n";
        if(p.running)p.togglePlay();
        render(L"movie");
        p.show(Panel::Tracks,p.tracksRoot,2);p.now+=180;render(L"moving");p.now+=400;render(L"subtitles");
        p.hidePanel(true);panel(L"audio",Panel::Tracks,1);
        p.hidePanel(true);
        Listing listing;listing.dir=sample.parent_path();listing.mediaOnly=true;
        for(auto& row:enumerate(listing).files)if(row.path!=sample)p.queue.add({row.path.wstring()});
        panel(L"queue",Panel::Queue);
        p.hidePanel(true);p.toggleSide(true);p.sideMotion.direct(1);render(L"sidebar");
        p.expanded=true;p.grid=true;render(L"library");
    }
    log<<"OK\n";
    if(!sample.empty())return CheckSuite(p,out,sample).run();
    return 0;
}
inline int verifyWindow(Player& p,const fs::path& out,const fs::path& sample){
    std::ofstream log(out/L"window.txt");log<<std::unitbuf;
    CheckSuite q(p,out,sample);p.render();
    auto reallyHidden=[&](){return !IsWindowVisible(p.wnd);};
    q.expect(reallyHidden(),"diagnostic window starts hidden");
    q.expect(p.graphics().swap!=nullptr&&p.graphics().screen!=nullptr,"desktop flip chain created");
    MONITORINFO m=p.monitorInfo();auto maxW=m.rcMonitor.right-m.rcMonitor.left,maxH=m.rcMonitor.bottom-m.rcMonitor.top;
    int widths[]={640,850,1220,1600,1920,1280};
    for(int w:widths){
        int h=max(420,w*9/16);
        SetWindowPos(p.wnd,nullptr,0,0,w,h,SWP_NOZORDER|SWP_NOACTIVATE|SWP_NOMOVE);
        p.render();RECT r{};GetClientRect(p.wnd,&r);
        q.expect(p.graphics().width==unsigned(r.right)&&p.graphics().height==unsigned(r.bottom),"window back buffer resized to "+std::to_string(w));
    }
    p.toggleFull();p.render();
    q.expect(p.fullscreen&&p.graphics().width==unsigned(maxW)&&p.graphics().height==unsigned(maxH),"fullscreen dimensions match monitor");
    p.toggleFull();p.render();q.expect(!p.fullscreen&&p.W>700,"restore fullscreen");
    p.toggleMini();p.render();q.expect(p.mini&&p.W<600,"compact window");
    p.toggleMini();p.render();q.expect(!p.mini&&p.W>700,"restore compact");
    q.expect(reallyHidden(),"diagnostics never show a window");
    if(!sample.empty())p.loadPaths({sample.wstring()},false,true);
    auto start=ticks();int messages=0,frames=0;
    auto baseline=p.engine.frames->produced.load();
    bool changed=false;
    double renderMs=0,worst=0;
    while(ticks()-start<2750){
        MSG msg{};
        while(PeekMessageW(&msg,nullptr,0,0,PM_REMOVE)){
            if(msg.message==WM_NEW_FRAME)++messages;
            if(msg.message==WM_QUIT)return 2;
            TranslateMessage(&msg);DispatchMessageW(&msg);
        }
        p.now=ticks();
        if(!changed&&p.now-start>800){p.show(Panel::Tracks,p.tracksRoot,2);changed=true;}
        if(p.engine.frames->pending||p.animating||p.ui.motion.running(p.now)){
            double before=ticks();p.render();double elapsed=ticks()-before;
            renderMs+=elapsed;worst=max(worst,elapsed);frames++;
        }else std::this_thread::sleep_for(std::chrono::milliseconds(2));
    }
    log<<"messages="<<messages<<" rendered="<<frames<<" decoded="<<p.engine.frames->produced.load()-baseline
       <<" time-ms="<<p.position<<" mean-render-ms="<<renderMs/max(frames,1)<<" worst-ms="<<worst<<"\n";
    if(!sample.empty()){
        q.expect(p.running&&p.position>750&&messages>8&&p.graphics().frame,"real message loop, playback and timer");
        q.expect(p.ui.panel==Panel::Tracks&&p.ui.motion.at(p.now)==1,"actual timed lens completed");
    }
    log<<"SUMMARY "<<q.passed<<" passed, "<<q.failed<<" failed\n";
    return q.failed?1:0;
}
