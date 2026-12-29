#include "../src/engine.h"
#include <iostream>
int wmain(int argc,wchar_t**argv){
    if(argc<2)return 2;
    CoInitializeEx(nullptr,COINIT_MULTITHREADED);
    SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32|LOAD_LIBRARY_SEARCH_USER_DIRS);
    std::cout<<std::unitbuf;
    try{
        Engine e;e.init(nullptr,false);Settings s;
        auto& api=e.api;
        for(int file=1;file<argc;++file){
            auto path=fs::absolute(argv[file]);
            std::cout<<"FILE "<<utf8(path.filename().wstring())<<"\n";
            if(!e.open(path.wstring(),s))return 3;
            auto time=ticks();
            while(ticks()-time<2500&&e.state()!=libvlc_Playing)std::this_thread::sleep_for(std::chrono::milliseconds(10));
            e.applyRunning(s);std::this_thread::sleep_for(std::chrono::milliseconds(900));
            auto info=e.info();std::cout<<info.w<<"x"<<info.h<<" "<<info.channels<<"ch "<<e.length()<<"ms\n";
            auto dump=[&]{
                libvlc_media_track_t** list=nullptr;auto n=api.v_media_tracks_get(e.media,&list);
                for(unsigned i=0;i<n;++i){
                    auto t=list[i];if(!t)continue;
                    std::cout<<"trk "<<int(t->i_type)<<" "<<t->i_id<<" "<<ansiId(t->psz_language)<<" "<<ansiId(t->psz_description)<<"\n";
                }
                if(list)api.v_media_tracks_release(list,n);
                libvlc_media_slave_t** slaves=nullptr;
                unsigned count=api.v_media_slaves_get(e.media,&slaves);
                for(unsigned i=0;i<count;i++)if(auto t=slaves[i])std::cout<<"slave "<<int(t->i_type)<<" "<<t->i_priority<<" "<<ansiId(t->psz_uri)<<"\n";
                if(slaves)api.v_media_slaves_release(slaves,count);
                for(auto kind:{TrackKind::Audio,TrackKind::Sub}){
                    auto items=e.tracks(kind);
                    for(auto& row:items)std::cout<<" id="<<row.id<<" "<<utf8(row.name)<<" ";std::cout<<"active="<<e.selected(kind)<<"\n";
                }
            };
            dump();
            if(file==1){
                fs::path other=path.parent_path()/L"A Lake at Sunset.pl.srt";
                std::cout<<"addition "<<e.addSlave(other.wstring())<<"\n";
                std::this_thread::sleep_for(std::chrono::milliseconds(220));dump();
            }
            libvlc_chapter_description_t** chapters=nullptr;
            int n=api.v_media_player_get_full_chapter_descriptions(e.mp,-1,&chapters);
            std::cout<<"chapters="<<n<<"\n";
            for(int i=0;i<n;i++)if(auto t=chapters[i])std::cout<<ansiId(t->psz_name)<<" "<<t->i_time_offset<<" "<<t->i_duration<<"\n";
            if(chapters)api.v_chapter_descriptions_release(chapters,n);
            if(n>1){e.chapter(1);std::this_thread::sleep_for(std::chrono::milliseconds(120));std::cout<<"chapter="<<e.chapter()<<" pos="<<e.position()<<"\n";}
            int start=api.v_audio_get_volume(e.mp);
            std::cout<<"level="<<start<<" ";
            s.set(P::volume,43);e.volume(s);std::this_thread::sleep_for(std::chrono::milliseconds(150));
            std::cout<<"after="<<api.v_audio_get_volume(e.mp)<<" ";
            s.set(P::mute,1);e.volume(s);std::this_thread::sleep_for(std::chrono::milliseconds(150));
            std::cout<<"mute="<<api.v_audio_get_mute(e.mp)<<" ";
            s.set(P::mute,0);s.set(P::volume,80);e.volume(s);
            e.refreshDevices();std::cout<<"devices="<<e.devices.size()<<"\n";
            e.stop();
        }
    }catch(std::exception &ex){std::cout<<ex.what();return 5;}
    return 0;
}
