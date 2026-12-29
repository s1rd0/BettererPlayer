// Compare identical workloads on the same machine and media. Timings are
// off-screen. They include GPU work, without waiting for desktop refresh.
#include "../src/player.h"
#include <iostream>

struct GpuCompletion {
    Renderer& g;
    ComPtr<ID3D11Query> done;
    explicit GpuCompletion(Renderer& graphics):g(graphics){
        D3D11_QUERY_DESC query{D3D11_QUERY_EVENT,0};
        check(g.gpu->CreateQuery(&query,&done));
    }
    void wait(){
        g.ctx->End(done.Get());g.ctx->Flush();
        HRESULT hr;
        while((hr=g.ctx->GetData(done.Get(),nullptr,0,D3D11_ASYNC_GETDATA_DONOTFLUSH))==S_FALSE)SwitchToThread();
        check(hr);
    }
};
static int measurePlayer(const fs::path& sample,const fs::path& root){
    const auto start=ticks();
    auto instance=std::make_unique<Player>();
    auto& p=*instance;
    p.offscreen=true;
    p.configure(root/L"benchmark-profile",true);
    p.prefs.set(P::osd,0);p.prefs.set(P::hints,0);
    p.homeDir=p.knownVideo=sample.parent_path();
    p.initialize({});
    const auto init=ticks();
    auto& g=p.graphics();
    GpuCompletion sync(g);
    p.render();sync.wait();
    const auto shown=ticks();
    p.loadPaths({sample.wstring()},false,true);
    while(!g.frame&&ticks()-shown<5000){
        p.now=ticks();p.poll();
        if(p.engine.frames->pending)p.render();
        else std::this_thread::sleep_for(std::chrono::milliseconds(1));
    }
    if(!g.frame)throw std::runtime_error("No video decoded");
    sync.wait();const auto video=ticks();
    while((!p.running||p.position<120)&&ticks()-video<1800){
        p.now=ticks();p.poll();
        if(p.engine.frames->pending)p.render();
        std::this_thread::sleep_for(std::chrono::milliseconds(2));
    }
    p.engine.pause(true);
    while(p.engine.state()!=libvlc_Paused&&ticks()-video<2600)std::this_thread::sleep_for(std::chrono::milliseconds(2));
    p.poll();p.now=ticks();
    p.resize(1920,1080,1);
    auto renderBatch=[&](auto frame,int count){
        for(int i=0;i<8;i++){frame(i);p.render();}
        sync.wait();
        const auto begin=ticks();
        for(int i=0;i<count;++i){frame(i);p.render();}
        sync.wait();return (ticks()-begin)/count;
    };
    auto advance=[&](int){p.now+=1000./60;};
    auto movie=renderBatch(advance,120);
    p.show(Panel::Prefs,{},int(Page::Glass));p.ui.motion.direct(1);
    auto preferences=renderBatch(advance,120);
    p.hidePanel(true);p.render();
    p.show(Panel::Tracks,p.tracksRoot,2);
    auto glass=renderBatch([&](int i){p.now=p.ui.motion.start+(i%24+.5)*400./24;},120);
    p.hidePanel(true);
    p.queue.clear();
    vector<wstring> list;list.reserve(10000);
    for(int i=0;i<10000;i++)list.push_back((sample.parent_path()/(L"Video "+to_wstring(i)+L".mp4")).wstring());
    p.queue.add(list);p.queue.index=0;
    for(int i=0;i<40;++i)p.cache[list[i]].asked=true;
    p.show(Panel::Queue);p.ui.motion.direct(1);
    auto playlist=renderBatch(advance,120);
    p.shutdown();
    std::cout<<std::fixed<<std::setprecision(3)<<init-start<<","<<shown-start<<","<<video-shown<<","
             <<movie<<","<<preferences<<","<<glass<<","<<playlist<<"\n";
    return 0;
}
int wmain(int argc,wchar_t**argv){
    if(argc!=2)return 2;
    CoInitializeEx(nullptr,COINIT_MULTITHREADED);
    SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32|LOAD_LIBRARY_SEARCH_USER_DIRS);
    int status=1;
    try{status=measurePlayer(fs::absolute(argv[1]),fs::absolute(argv[0]).parent_path());}
    catch(std::exception& e){std::cerr<<e.what()<<"\n";}
    CoUninitialize();return status;
}
