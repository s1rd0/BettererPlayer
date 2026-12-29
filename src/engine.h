#pragma once
#include "vlc_api.h"
#include "files.h"
#include "frames.h"

enum class TrackKind {Sub,Audio,Video};
struct Track {int id;wstring name;wstring external;};
struct Chapter {wstring name;i64 start=-1;};
struct Device {string id;wstring name;};
struct MediaInfo {
    unsigned w=0,h=0,channels=0,sampleRate=0;
    float sar=1,fps=0;
    wstring videoCodec,audioCodec,title,artist,album;
};
struct Engine {
    VlcApi api;
    std::shared_ptr<VideoMail> frames=std::make_shared<VideoMail>();
    std::array<std::jthread,2> retiring;
    size_t retireSlot=0;
    string chosenDevice;
    libvlc_instance_t *vlc=nullptr;
    libvlc_instance_t *styled=nullptr;
    vector<string> styleArgs;
    bool hardware=false;
    libvlc_media_player_t *mp=nullptr;
    libvlc_media_t *media=nullptr;
    libvlc_dialog_cbs dialog{};
    std::mutex noticeLock;
    wstring notice;
    bool testing=false;
    HWND wnd=nullptr;
    vector<Device> devices;
    vector<wstring> presets;
    std::array<float,10> frequencies{};
    Engine()=default;
    Engine(const Engine&)=delete;
    ~Engine(){shutdown();}
    libvlc_instance_t* playbackInstance()const{return styled?styled:vlc;}
    void releaseStyle() {
        if(styled){api.v_dialog_set_callbacks(styled,nullptr,nullptr);api.v_release(styled);styled=nullptr;}
    }
    void shutdown() {
        if(mp){
            if(subtitleStarting())finishStartup(mp,*frames);
            api.v_media_player_stop(mp);api.v_media_player_release(mp);mp=nullptr;
        }
        for(auto& job:retiring)if(job.joinable())job.join();
        if(media){api.v_media_release(media);media=nullptr;}
        releaseStyle();
        if(vlc){api.v_dialog_set_callbacks(vlc,nullptr,nullptr);api.v_release(vlc);vlc=nullptr;}
        frames->reset();
    }
    void report(wstring message) {
        {std::lock_guard lock(noticeLock);notice=std::move(message);}
        if(wnd)PostMessageW(wnd,WM_VLC_NOTICE,0,0);
    }
    wstring takeNotice(){std::lock_guard lock(noticeLock);return std::exchange(notice,{});}
    void init(HWND handle,bool dummy=false,const fs::path& directory={}) {
        wnd=handle;frames->wnd=handle;testing=dummy;
        api.load(directory);
        styleArgs=options(Settings{});
        vlc=makeInstance(styleArgs);
        if(!vlc) throw std::runtime_error(utf8(tr(L"Cannot start libVLC. "))+ansiId(api.v_errmsg()));
        api.v_set_user_agent(vlc,"Betterer Player","BettererPlayer/1.1.0");
        dialog.pf_display_error=[](void *data,const char* title,const char*) {
            static_cast<Engine*>(data)->report(title?wide(title):tr(L"Could not play this media"));
        };
        dialog.pf_display_login=[](void *p,libvlc_dialog_id *id,const char*,const char*,const char*,bool) {
            auto &e=*static_cast<Engine*>(p);e.api.v_dialog_dismiss(id);e.report(tr(L"This source requires a login."));
        };
        dialog.pf_display_question=[](void *p,libvlc_dialog_id *id,const char*,const char*,libvlc_dialog_question_type,const char*,const char*,const char*) {
            auto &e=*static_cast<Engine*>(p);e.api.v_dialog_dismiss(id);e.report(tr(L"This source requires confirmation."));
        };
        dialog.pf_cancel=[](void *p,libvlc_dialog_id *id) {static_cast<Engine*>(p)->api.v_dialog_dismiss(id);};
        api.v_dialog_set_callbacks(vlc,&dialog,this);
        mp=createPlayer(vlc);if(!mp)throw std::runtime_error("libvlc_media_player_new");
        for(unsigned i=0;i<api.v_audio_equalizer_get_preset_count();i++) {
            auto p=api.v_audio_equalizer_get_preset_name(i);presets.push_back(p?wide(p):to_wstring(i+1));
        }
        for(unsigned i=0;i<frequencies.size();i++)frequencies[i]=api.v_audio_equalizer_get_band_frequency(i);
    }
    vector<string> options(const Settings& s)const{
        vector<string> args={"--ignore-config","--no-media-library","--no-video-title-show","--no-osd",
            "--no-metadata-network-access","--no-video-deco","--no-snapshot-preview","--no-mouse-events",
            "--no-keyboard-events","--no-lua","--quiet","--stats"};
        // The build produces a relocatable plugin index for the bundled modules.
        // Fall back to discovery if the index is missing or a custom engine is used.
        if(api.indexed)args.emplace_back("--no-plugins-scan");
        if(testing)args.emplace_back("--aout=dummy");
        auto num=[&](string key,int n){args.push_back("--"+key+"="+std::to_string(n));};
        num("freetype-rel-fontsize",subSizes[s[P::subSize]]);
        num("freetype-color",subColors[s[P::subColor]]);
        num("freetype-opacity",s[P::subOpacity]*255/100);
        num("freetype-background-opacity",s[P::subBack]*255/100);
        num("freetype-outline-thickness",s[P::subOutline]*2);
        args.emplace_back(s[P::subBold]?"--freetype-bold":"--no-freetype-bold");
        num("sub-margin",s[P::subPosition]);
        if(s[P::subEncoding])args.emplace_back(string("--subsdec-encoding=")+encodings[s[P::subEncoding]]);
        return args;
    }
    libvlc_instance_t* makeInstance(const vector<string>& args) {
        vector<const char*> ptr;for(auto& x:args)ptr.push_back(x.c_str());
        return api.v_new(int(ptr.size()),ptr.data());
    }
    libvlc_media_player_t* createPlayer(libvlc_instance_t* instance,VideoMail* output=nullptr) {
        auto player=api.v_media_player_new(instance);if(!player)return nullptr;
        if(!chosenDevice.empty())api.v_audio_output_device_set(player,nullptr,chosenDevice.c_str());
        api.v_video_set_callbacks(player,VideoMail::lock,nullptr,VideoMail::display,output?output:frames.get());
        api.v_video_set_format_callbacks(player,VideoMail::format,VideoMail::clean);
        return player;
    }
    // FreeType in VLC 3 takes its style from the instance, not the current media.
    // Do not tear down the shared instance used by preview and export jobs.
    bool configureStyle(const Settings& s) {
        auto args=options(s);if(args==styleArgs)return true;
        auto candidate=args==options(Settings{})?vlc:makeInstance(args);
        if(!candidate)return false;
        auto player=createPlayer(candidate);
        if(!player){if(candidate!=vlc)api.v_release(candidate);return false;}
        if(candidate!=vlc){
            api.v_set_user_agent(candidate,"Betterer Player","BettererPlayer/1.1.0");
            api.v_dialog_set_callbacks(candidate,&dialog,this);
        }
        api.v_media_player_release(mp);releaseStyle();
        styled=candidate==vlc?nullptr:candidate;mp=player;styleArgs=std::move(args);return true;
    }
    void refreshDevices() {
        devices.clear();
        auto list=api.v_audio_output_device_enum(mp);
        for(auto p=list;p;p=p->p_next)if(p->psz_device)devices.push_back({p->psz_device,wide(p->psz_description?p->psz_description:p->psz_device)});
        if(list)api.v_audio_output_device_list_release(list);
    }
    string currentDevice(){
        char* p=api.v_audio_output_device_get(mp);if(!p)return {};
        string out=p;api.v_free(p);return out;
    }
    void setDevice(int i){
        if(i<0||i>=(int)devices.size())return;
        chosenDevice=devices[i].id;
        api.v_audio_output_device_set(mp,nullptr,chosenDevice.c_str());
    }
    // VLC 3's subtitle decoder looks for the video output every 200 ms
    // (src/input/decoder.c, spu_new_buffer). Tearing the output down during
    // that first interval can block stop for all 30 retries.
    static constexpr double subtitleStartupMs=215;
    bool subtitleStarting()const{
        if(!media)return false;
        auto first=frames->firstFrame.load();
        if(first>0&&ticks()-first>=subtitleStartupMs)return false;
        auto status=state();
        return (status==libvlc_Playing||status==libvlc_Paused||status==libvlc_Opening||
                status==libvlc_Buffering)&&api.v_video_get_spu(mp)>=0;
    }
    void finishStartup(libvlc_media_player_t* player,VideoMail& output){
        auto deadline=ticks()+350;
        while(!output.firstFrame.load()&&ticks()<deadline)
            std::this_thread::sleep_for(std::chrono::milliseconds(3));
        if(auto first=output.firstFrame.load()){
            double remaining=first+subtitleStartupMs-ticks();
            if(remaining>0)std::this_thread::sleep_for(std::chrono::duration<double,std::milli>(remaining));
        }
        api.v_video_set_spu(player,-1);
    }
    bool retireStartingPlayer(){
        auto next=std::make_shared<VideoMail>();next->wnd=wnd;
        auto replacement=createPlayer(playbackInstance(),next.get());
        if(!replacement)return false;
        // Bound both decoder count and memory during repeated Next commands.
        // Old callbacks keep their own mailbox until libVLC has joined them.
        auto& job=retiring[retireSlot++%retiring.size()];
        if(job.joinable())job.join();
        frames->wnd=nullptr;
        auto old=std::exchange(mp,replacement);
        auto detached=std::exchange(frames,std::move(next));
        api.v_audio_set_track(old,-1);
        auto drain=[this,old,detached]{
            auto hr=CoInitializeEx(nullptr,COINIT_MULTITHREADED);
            finishStartup(old,*detached);
            api.v_media_player_stop(old);
            api.v_media_player_release(old);
            if(SUCCEEDED(hr))CoUninitialize();
        };
        try{job=std::jthread(drain);}catch(const std::system_error&){drain();}
        return true;
    }
    void stop(){
        if(mp&&media){
            if(subtitleStarting()){
                if(retireStartingPlayer())return;
                finishStartup(mp,*frames);
            }
            api.v_media_player_stop(mp);
        }
        frames->reset();
    }
    bool open(const wstring &path,const Settings &s) {
        if(!mp||path.empty())return false;
        if(isURL(path)&&!discURL(path)&&(!streamURL(path)||!s[P::allowNetwork]))return false;
        stop();takeNotice();
        if(media){api.v_media_release(media);media=nullptr;}
        if(!configureStyle(s))return false;
        string input=utf8(path);
        media=isURL(path)?api.v_media_new_location(playbackInstance(),input.c_str()):api.v_media_new_path(playbackInstance(),input.c_str());
        if(!media)return false;
        auto opt=[&](string v){api.v_media_add_option(media,(":"+v).c_str());};
        auto num=[&](string v,int n){opt(v+"="+std::to_string(n));};
        num("network-caching",s[P::networkCache]);num("file-caching",s[P::fileCache]);
        opt(s[P::dropLate]?"drop-late-frames":"no-drop-late-frames");
        hardware=s[P::hwDecode]&&!s[P::subEnabled];
        opt(hardware?"avcodec-hw=any":"avcodec-hw=none");
        opt(s[P::subAuto]?"sub-autodetect-file":"no-sub-autodetect-file");
        if(s[P::subLang])opt(string("sub-language=")+languages[s[P::subLang]]);
        if(s[P::audioLang])opt(string("audio-language=")+languages[s[P::audioLang]]);
        api.v_media_player_set_media(mp,media);
        volume(s);eq(s);
        if(api.v_media_player_play(mp)!=0)return false;
        return true;
    }
    bool openCamera(const wstring &camera,const wstring &microphone,const Settings& s) {
        stop();takeNotice();
        if(media)api.v_media_release(media);
        hardware=false;
        media=api.v_media_new_location(playbackInstance(),"dshow://");
        if(!media)return false;
        if(!camera.empty())api.v_media_add_option(media,(":dshow-vdev="+utf8(camera)).c_str());
        api.v_media_add_option(media,microphone.empty()?":dshow-adev=none":(":dshow-adev="+utf8(microphone)).c_str());
        api.v_media_add_option(media,":live-caching=250");
        api.v_media_player_set_media(mp,media);
        volume(s);return api.v_media_player_play(mp)==0;
    }
    void applyRunning(const Settings& s){
        volume(s);rate(s[P::speed]);adjust(s);delays(s);
        if(s[P::soundChannel])channel(s[P::soundChannel]);
        if(!s[P::subEnabled])select(TrackKind::Sub,-1);
        if(s[P::deinterlace])deinterlace(true);
    }
    libvlc_state_t state()const{return mp?api.v_media_player_get_state(mp):libvlc_NothingSpecial;}
    i64 length()const{return media?api.v_media_player_get_length(mp):-1;}
    i64 position()const{return media?api.v_media_player_get_time(mp):-1;}
    bool seekable()const{return mp&&media&&api.v_media_player_is_seekable(mp)!=0;}
    void pause(bool p){if(media)api.v_media_player_set_pause(mp,p);}
    void step(){if(media)api.v_media_player_next_frame(mp);}
    bool seek(i64 ms){
        if(!seekable()) return false;
        i64 len=length();api.v_media_player_set_time(mp,clamp<i64>(ms,0,len>0?len-1:INT64_MAX));return true;
    }
    bool rate(int n){return api.v_media_player_set_rate(mp,n*.01f)==0;}
    void volume(const Settings &s) {
        if(!mp)return;
        api.v_audio_set_mute(mp,s[P::mute]);api.v_audio_set_volume(mp,s[P::volume]);
    }
    bool addSlave(const wstring& path,TrackKind type=TrackKind::Sub) {
        if(!media||!mp||isURL(path))return false;
        const auto key=fileKey(fs::path(path).lexically_normal().wstring());
        for(const auto& row:tracks(type)){
            if(!row.external.empty()&&fileKey(row.external)==key)
                return selected(type)==row.id||select(type,row.id);
        }
        // A newly attached file can precede its appearance in the track list.
        // Do not register a duplicate stream while VLC is parsing the file.
        for(const auto& item:externalFiles(type))if(fileKey(item)==key)return true;
        auto temp=api.v_media_new_path(vlc,utf8(path).c_str());
        if(!temp)return false;
        auto uri=api.v_media_get_mrl(temp);api.v_media_release(temp);if(!uri)return false;
        int ret=api.v_media_player_add_slave(mp,type==TrackKind::Sub?libvlc_media_slave_type_subtitle:libvlc_media_slave_type_audio,uri,true);
        api.v_free(uri);return ret==0;
    }
    void delays(const Settings& s) {
        if(!media)return;
        api.v_video_set_spu_delay(mp,i64(s[P::subDelay])*1000);
        api.v_audio_set_delay(mp,i64(s[P::audioDelay])*1000);
    }
    void channel(int n){api.v_audio_set_channel(mp,n+1);}
    int selected(TrackKind kind)const{
        if(!media)return -1;
        switch(kind){
            case TrackKind::Sub:return api.v_video_get_spu(mp);
            case TrackKind::Audio:return api.v_audio_get_track(mp);
            default:return api.v_video_get_track(mp);
        }
    }
    bool select(TrackKind kind,int id){
        if(!media)return false;
        switch(kind){
            case TrackKind::Sub:{
                if(api.v_video_set_spu(mp,id)!=0)return false;
                // Refresh the cue that spans this instant, including while paused.
                // A newly selected slave can otherwise wait for the next cue.
                if(seekable()&&position()>0)seek(position());
                return true;
            }
            case TrackKind::Audio:return api.v_audio_set_track(mp,id)==0;
            default:return api.v_video_set_track(mp,id)==0;
        }
    }
    vector<wstring> externalFiles(TrackKind kind) {
        vector<wstring> result;
        if(!media||kind==TrackKind::Video)return result;
        auto wanted=kind==TrackKind::Sub?libvlc_media_slave_type_subtitle:libvlc_media_slave_type_audio;
        libvlc_media_slave_t** slaves=nullptr;
        auto count=api.v_media_slaves_get(media,&slaves);
        for(unsigned i=0;slaves&&i<count;i++){
            auto* entry=slaves[i];
            if(!entry||entry->i_type!=wanted)continue;
            auto uri=entry->psz_uri?wide(entry->psz_uri):L"";
            auto path=uri.starts_with(L"file://")?decodeFileURL(uri):wstring{};
            result.push_back(fs::path(path).lexically_normal().wstring());
        }
        if(slaves)api.v_media_slaves_release(slaves,count);
        return result;
    }
    vector<Track> tracks(TrackKind kind) {
        vector<Track> out;if(!media)return out;
        auto first=kind==TrackKind::Sub?api.v_video_get_spu_description(mp):
            kind==TrackKind::Audio?api.v_audio_get_track_description(mp):api.v_video_get_track_description(mp);
        for(auto p=first;p;p=p->p_next) {
            wstring t=p->i_id==-1?tr(L"Disabled"):p->psz_name?wide(p->psz_name):tr(L"Track ")+to_wstring(p->i_id+1);
            if(t.starts_with(L"Track "))t=tr(L"Track ")+t.substr(6);
            const std::pair<wstring_view,wstring_view> names[]={
                {L"[Polish]",tr(L"[Polish]")},{L"[English]",tr(L"[English]")},{L"[German]",tr(L"[German]")},
                {L"[French]",tr(L"[French]")},{L"[Spanish]",tr(L"[Spanish]")},{L"[Italian]",tr(L"[Italian]")},
                {L"[Ukrainian]",tr(L"[Ukrainian]")},{L"[Japanese]",tr(L"[Japanese]")},{L"[Russian]",tr(L"[Russian]")}
            };
            for(auto [source,label]:names)if(t.ends_with(source)){t.replace(t.size()-source.size(),source.size(),label);break;}
            out.push_back({p->i_id,std::move(t),{}});
        }
        if(first)api.v_track_description_list_release(first);
        // VLC 3 reports external files in input order without per-file stream IDs.
        // Preserve the native labels for mixed / multi-track sources.
        auto paths=externalFiles(kind);
        if(!paths.empty()&&paths.size()==size_t(std::count_if(out.begin(),out.end(),[](auto& t){return t.id>=0;}))){
            size_t i=0;
            for(auto& row:out)if(row.id>=0){
                row.external=paths[i++];
                if(!row.external.empty())row.name=fs::path(row.external).filename().wstring();
            }
        }
        return out;
    }
    void adjust(const Settings& s) {
        if(!media)return;
        bool on=s[P::bright]!=100||s[P::contrastVideo]!=100||s[P::saturation]!=100||s[P::gamma]!=100;
        api.v_video_set_adjust_int(mp,libvlc_adjust_Enable,on?1:0);
        if(!on)return;
        api.v_video_set_adjust_float(mp,libvlc_adjust_Brightness,s[P::bright]*.01f);
        api.v_video_set_adjust_float(mp,libvlc_adjust_Contrast,s[P::contrastVideo]*.01f);
        api.v_video_set_adjust_float(mp,libvlc_adjust_Saturation,s[P::saturation]*.01f);
        api.v_video_set_adjust_float(mp,libvlc_adjust_Gamma,s[P::gamma]*.01f);
    }
    void deinterlace(bool on){if(media)api.v_video_set_deinterlace(mp,on?"yadif":"");}
    bool eq(const Settings &s) {
        if(!mp)return false;
        if(!s[P::eqOn])return api.v_media_player_set_equalizer(mp,nullptr)==0;
        auto e=api.v_audio_equalizer_new();if(!e)return false;
        api.v_audio_equalizer_set_preamp(e,.1f*s[P::eqGain]);
        for(unsigned i=0;i<s.eq.size();++i)api.v_audio_equalizer_set_amp_at_index(e,s.eq[i]*.1f,i);
        int result=api.v_media_player_set_equalizer(mp,e);
        api.v_audio_equalizer_release(e);return result==0;
    }
    void preset(int index,Settings& s){
        if(index<0||index>=int(presets.size()))return;
        auto e=api.v_audio_equalizer_new_from_preset(unsigned(index));if(!e)return;
        s.set(P::eqGain,int(std::round(api.v_audio_equalizer_get_preamp(e)*10)));
        for(unsigned i=0;i<s.eq.size();++i)s.eq[i]=int(std::round(api.v_audio_equalizer_get_amp_at_index(e,i)*10));
        api.v_audio_equalizer_release(e);s.set(P::eqOn,1);eq(s);
    }
    MediaInfo info() {
        MediaInfo out;if(!media)return out;
        auto get=[&](auto field){return api.take(api.v_media_get_meta(media,field));};
        out.artist=get(libvlc_meta_Artist);out.title=get(libvlc_meta_Title);out.album=get(libvlc_meta_Album);
        libvlc_media_track_t** list=nullptr;
        auto n=api.v_media_tracks_get(media,&list);
        for(unsigned i=0;i<n;++i) {
            auto t=list[i];if(!t)continue;
            char codec[5]{};memcpy(codec,&t->i_codec,4);
            for(char &c:codec) if(c&&((unsigned char)c<32||(unsigned char)c>126))c=' ';
            auto fourcc=trim(wide(codec));CharUpperBuffW(fourcc.data(),(DWORD)fourcc.size());
            if(t->i_type==libvlc_track_video&&t->video&&!out.w) {
                auto p=t->video;out.h=p->i_height;out.w=p->i_width;
                if(p->i_sar_den&&p->i_sar_num)out.sar=float(p->i_sar_num)/p->i_sar_den;
                if(p->i_frame_rate_den)out.fps=float(p->i_frame_rate_num)/p->i_frame_rate_den;
                out.videoCodec=fourcc;
            }
            if(t->i_type==libvlc_track_audio&&t->audio&&!out.channels) {
                out.channels=t->audio->i_channels;out.sampleRate=t->audio->i_rate;out.audioCodec=fourcc;
            }
        }
        if(list)api.v_media_tracks_release(list,n);
        return out;
    }
    libvlc_media_stats_t stats(){
        libvlc_media_stats_t s{};if(media)api.v_media_get_stats(media,&s);return s;
    }
    int chapters() const{return media?max(0,api.v_media_player_get_chapter_count(mp)):0;}
    vector<Chapter> chapterInfo()const{
        vector<Chapter> result;
        if(!media)return result;
        libvlc_chapter_description_t** list=nullptr;
        int n=api.v_media_player_get_full_chapter_descriptions(mp,-1,&list);
        int total=n>0?n:chapters();
        for(int i=0;i<total;++i) {
            auto entry=list&&i<n?list[i]:nullptr;
            auto name=entry&&entry->psz_name?trim(wide(entry->psz_name)):wstring{};
            if(name.empty())name=tr(L"Chapter ")+to_wstring(i+1);
            result.push_back({std::move(name),entry?entry->i_time_offset:-1});
        }
        if(list)api.v_chapter_descriptions_release(list,n);
        return result;
    }
    int chapter() const{return media?api.v_media_player_get_chapter(mp):-1;}
    void chapter(int n){if(media&&n>=0&&n<chapters())api.v_media_player_set_chapter(mp,n);}
};
