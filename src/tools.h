#pragma once
#include "engine.h"
#include "files.h"

struct ExportJob {
    Engine* owner=nullptr;
    libvlc_media_player_t* player=nullptr;
    fs::path file,temp;
    float progress=0;
    bool complete=false;
    wstring error;
    ~ExportJob(){stop();}
    bool active()const{return player!=nullptr;}
    void stop(){
        if(!player)return;
        auto& api=owner->api;
        api.v_media_player_stop(player);api.v_media_player_release(player);player=nullptr;
    }
    bool start(Engine& engine,const fs::path& input,const fs::path& output,int format) {
        if(player)return false;
        progress=0;complete=false;error.clear();
        owner=&engine;auto& api=engine.api;
        file=output;temp=file.parent_path()/(L"bp-"+to_wstring(GetCurrentProcessId())+L"-"+to_wstring(GetTickCount64())+L".part");
        std::error_code ec;
        if(!input.is_absolute()||!output.is_absolute()||!fs::is_regular_file(input,ec)||!playable(fileType(input))
            ||fs::exists(output,ec)||fs::exists(temp,ec)){
            error=L"Wybierz plik wejściowy i nową nazwę pliku wynikowego.";return false;
        }
        // Keep the user's output name out of the VLC stream-output grammar.
        string dst=utf8(temp.generic_wstring());
        if(dst.find_first_of("\"'\r\n{}")!=string::npos){
            error=L"Wybierz folder bez znaków cudzysłowu i nawiasów klamrowych.";return false;
        }
        auto m=api.v_media_new_path(engine.vlc,utf8(input.wstring()).c_str());
        if(!m){error=L"Nie można wczytać pliku.";return false;}
        string chain=format==0?"transcode{vcodec=h264,vb=4000,acodec=mp4a,ab=192,channels=2,samplerate=48000}":
            format==1?"transcode{vcodec=none,acodec=mp3,ab=192,channels=2,samplerate=44100}":
                      "transcode{vcodec=none,acodec=s16l,channels=2,samplerate=48000}";
        string mux=format==0?"mp4":format==1?"raw":"wav";
        string option=":sout=#"+chain+":std{access=file,mux="+mux+",dst='"+dst+"'}";
        api.v_media_add_option(m,option.c_str());api.v_media_add_option(m,":no-sout-all");
        api.v_media_add_option(m,":no-sout-spu");api.v_media_add_option(m,":no-sub-autodetect-file");
        if(format!=0)api.v_media_add_option(m,":no-video");
        player=api.v_media_player_new(engine.vlc);
        if(player)api.v_media_player_set_media(player,m);
        api.v_media_release(m);
        if(!player||api.v_media_player_play(player)!=0){stop();error=L"Nie można uruchomić konwersji.";return false;}
        return true;
    }
    bool update(){
        if(!player)return false;
        auto& api=owner->api;
        auto state=api.v_media_player_get_state(player);
        progress=sat(api.v_media_player_get_position(player));
        if(state==libvlc_Error||state==libvlc_Ended||state==libvlc_Stopped){
            stop();
            std::error_code ec;
            if(state==libvlc_Ended&&fs::file_size(temp,ec)>32&&!ec&&MoveFileExW(temp.c_str(),file.c_str(),MOVEFILE_WRITE_THROUGH)){
                complete=true;progress=1;
            }else error=L"Nie udało się zapisać wyniku. Sprawdź format i folder.";
            return true;
        }
        return false;
    }
    void cancel(){
        bool wasActive=active();stop();
        if(wasActive&&!temp.empty())DeleteFileW(temp.c_str());
        progress=0;complete=false;error.clear();
    }
};
