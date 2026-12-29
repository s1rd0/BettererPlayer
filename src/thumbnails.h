#pragma once
#include "engine.h"
#include "files.h"

struct PreviewData {
    wstring path;
    int position=-1;
    unsigned w=0,h=0;
    i64 duration=-1;
    vector<BYTE> pixels;
    bool requestImage=false;
};
struct Thumbnails {
    Engine *engine=nullptr;
    HWND wnd=nullptr;
    std::mutex guard;std::condition_variable cv;
    std::deque<PreviewData> requests,ready;
    std::thread worker;
    std::atomic_bool terminate=false;
    std::atomic_uint generation=0,hoverGen=0;
    struct Buffer {
        vector<BYTE> memory,pixels;
        BYTE* data=nullptr;
        std::atomic_int written=0;
        std::mutex guard;
        explicit Buffer(size_t size):memory(size+64),pixels(size){
            data=reinterpret_cast<BYTE*>((reinterpret_cast<uintptr_t>(memory.data())+63u)&~uintptr_t(63));
        }
        static void* lock(void* p,void** planes) noexcept{*planes=static_cast<Buffer*>(p)->data;return p;}
        static void show(void* p,void*) noexcept{
            auto& b=*static_cast<Buffer*>(p);std::lock_guard hold(b.guard);memcpy(b.pixels.data(),b.data,b.pixels.size());++b.written;
        }
    };
    void start(Engine* e,HWND h){engine=e;wnd=h;worker=std::thread([this]{loop();});}
    bool request(const wstring &path,bool wantPicture,int position=-1) {
        if(!engine||isURL(path)||path.starts_with(L"\\\\")||!playable(fileType(path)))return false;
        PreviewData req;req.position=position;req.path=path;req.requestImage=wantPicture;
        std::lock_guard lock(guard);
        if(position>=0) {
            ++hoverGen;std::erase_if(requests,[](const auto& r){return r.position>=0;});
            requests.push_front(std::move(req));
        }else{
            // A thumbnail request can upgrade a pending duration lookup. Give
            // newly visible items priority during fast scrolling.
            for(auto& pending:requests)if(pending.position<0&&pending.path==path){
                pending.requestImage|=wantPicture;
                return true;
            }
            if(requests.size()>=120)return false;
            if(requests.size()<16)requests.push_back(std::move(req));
            else requests.insert(requests.begin()+(requests.front().position>=0),std::move(req));
        }
        cv.notify_one();return true;
    }
    void cancel() {
        std::lock_guard lock(guard);++generation;requests.clear();ready.clear();
    }
    std::deque<PreviewData> poll(){
        std::lock_guard lock(guard);return std::exchange(ready,{});
    }
    void decode(PreviewData& out,const std::function<bool()> &stale) {
        if(stale())return;
        std::error_code ec;
        if(!fs::is_regular_file(out.path,ec))return;
        auto& api=engine->api;
        auto m=api.v_media_new_path(engine->vlc,utf8(out.path).c_str());if(!m)return;
        auto media=std::unique_ptr<libvlc_media_t,decltype(api.v_media_release)>(m,api.v_media_release);
        unsigned w=0,h=0;
        if(out.position<0) {
            if(api.v_media_parse_with_options(m,libvlc_media_parse_local,1000)==0) {
                double started=ticks();
                while(!api.v_media_get_parsed_status(m)&&!stale()&&ticks()-started<1200)
                    std::this_thread::sleep_for(std::chrono::milliseconds(8));
                if(!api.v_media_get_parsed_status(m))api.v_media_parse_stop(m);
            }
            if(stale())return;
            out.duration=api.v_media_get_duration(m);
            libvlc_media_track_t** list=nullptr;
            unsigned n=api.v_media_tracks_get(m,&list);
            for(unsigned i=0;i<n;++i)if(list[i]&&list[i]->i_type==libvlc_track_video&&list[i]->video){
                w=list[i]->video->i_width;h=list[i]->video->i_height;break;
            }
            if(list)api.v_media_tracks_release(list,n);
        }else {w=16;h=9;}
        if(!out.requestImage||!w||!h||stale())return;
        // A separate, silent player renders a small offscreen frame on demand.
        out.w=320;out.h=clamp(unsigned(320.*h/w+.5),24u,480u);
        api.v_media_add_option(m,":no-audio");api.v_media_add_option(m,":no-spu");
        api.v_media_add_option(m,":no-sub-autodetect-file");api.v_media_add_option(m,":avcodec-hw=none");
        api.v_media_add_option(m,":no-input-repeat");
        Buffer buffer(size_t(out.w)*4*out.h);
        auto p=api.v_media_player_new(engine->vlc);if(!p)return;
        auto player=std::unique_ptr<libvlc_media_player_t,decltype(api.v_media_player_release)>(p,api.v_media_player_release);
        api.v_media_player_set_media(p,m);
        api.v_video_set_callbacks(p,Buffer::lock,nullptr,Buffer::show,&buffer);
        api.v_video_set_format(p,"RV32",out.w,out.h,out.w*4);
        if(api.v_media_player_play(p)!=0)return;
        double startAt=ticks();
        int mark=-1;
        while(!stale()&&ticks()-startAt<1550){
            auto state=api.v_media_player_get_state(p);
            if(state==libvlc_Ended||state==libvlc_Error||state==libvlc_Stopped)break;
            if(state==libvlc_Playing && mark<0&&api.v_media_player_is_seekable(p)){
                mark=buffer.written;
                auto length=api.v_media_player_get_length(p);
                if(out.duration<0)out.duration=length;
                auto targetTime=out.position<0?max<i64>(0,length/5):min<i64>(out.position,max<i64>(0,length-160));
                api.v_media_player_set_time(p,targetTime);
            }
            if((mark>=0&&buffer.written>=mark+2)||(mark<0&&buffer.written>1))break;
            std::this_thread::sleep_for(std::chrono::milliseconds(8));
        }
        api.v_media_player_stop(p);
        if(buffer.written&&!stale()){std::lock_guard lock(buffer.guard);out.pixels=std::move(buffer.pixels);}
    }
    void loop(){
        CoInitializeEx(nullptr,COINIT_MULTITHREADED);
        while(!terminate){
            std::unique_lock lock(guard);
            cv.wait(lock,[&]{return terminate||!requests.empty();});if(terminate)break;
            auto current=generation.load(),hover=hoverGen.load();
            auto task=std::move(requests.front());requests.pop_front();lock.unlock();
            auto stale=[&](){return terminate||current!=generation||(task.position>=0&&hover!=hoverGen);};
            try{decode(task,stale);}catch(...){}
            if(stale())continue;
            lock.lock();if(stale())continue;
            ready.push_back(std::move(task));if(wnd)PostMessageW(wnd,WM_META_READY,0,0);
        }
        CoUninitialize();
    }
    void finish(){
        {std::lock_guard lock(guard);terminate=true;++generation;}cv.notify_one();
        if(worker.joinable())worker.join();engine=nullptr;
    }
    ~Thumbnails(){finish();}
};
