#include "../src/renderer.h"
#include "../src/tools.h"
#include "../src/thumbnails.h"
int wmain(int argc,wchar_t**argv){
    if(argc<3)return 2;
    CoInitializeEx(nullptr,COINIT_MULTITHREADED);
    SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32|LOAD_LIBRARY_SEARCH_USER_DIRS);
    fs::path file=argv[1],out=argv[2];fs::create_directories(out);
    std::ofstream log(out/L"engine-log.txt");log<<std::unitbuf;
    try{
        Engine e;e.init(nullptr,true);
        Renderer g;g.init(nullptr,true);g.resize(1280,720,1);
        Settings s;bool ok=true;
        auto expect=[&](bool result,const char* label){log<<(result?"PASS ":"FAIL ")<<label<<"\n";if(!result)ok=false;};
        auto until=[&](auto condition,int timeout=4000){
            auto t=ticks();
            while(ticks()-t<timeout){
                if(auto f=e.frames->consume())g.upload(f->width,f->height,f->pitch,f->bytes);
                if(condition())return true;
                std::this_thread::sleep_for(std::chrono::milliseconds(6));
            }
            return false;
        };
        auto wait=[&](double ms){double end=ticks()+ms;until([&]{return ticks()>=end;});};
        auto snap=[&](wstring name){
            if(g.frame)g.framePng(out/(name+L".png"));
            log<<utf8(name)<<" state="<<e.state()<<" ms="<<e.position()<<" track="<<e.selected(TrackKind::Sub)<<" vol="<<e.api.v_audio_get_volume(e.mp)<<" frames="<<e.frames->produced<<"\n";
        };
        // A subtitle cue can arrive before libVLC creates a video output.
        // Switching then must not wait for VLC's six-second subtitle retry.
        bool switched=true;double slowest=0;
        for(int i=0;i<6&&switched;++i){
            switched=e.open(file.wstring(),s)&&until([&]{return e.frames->firstFrame.load()>0;});
            if(!switched)break;
            auto old=e.frames;
            bool retiring=e.subtitleStarting();
            auto start=ticks();
            e.stop();slowest=max(slowest,ticks()-start);
            switched=(!retiring||e.frames!=old)&&!e.frames->pending.load();
        }
        log<<"slowest-early-stop-ms="<<slowest<<"\n";
        expect(switched&&slowest<2000,"rapid switches with early subtitles keep frames isolated");
        expect(e.open(file.wstring(),s),"open");
        expect(until([&]{return e.state()==libvlc_Playing&&e.length()>0;}),"video started");
        e.applyRunning(s);
        expect(until([&]{return e.position()>1700&&g.frame;}),"1.7 seconds");
        snap(L"automatic");
        auto subs=e.tracks(TrackKind::Sub);int a=-1,b=-1;
        for(auto& row:subs){log<<row.id<<" "<<utf8(row.name)<<"\n";if(row.id>=0){if(a==-1)a=row.id;else b=row.id;}}
        expect(a>=0,"SRT subtitles detected");
        expect(e.select(TrackKind::Sub,-1),"disable subs");
        expect(until([&]{return e.selected(TrackKind::Sub)==-1;}),"subs off");
        wait(200);snap(L"off");
        expect(e.select(TrackKind::Sub,b>=0?b:a),"second subtitle");
        wait(550);snap(L"second");
        e.pause(true);wait(180);expect(e.select(TrackKind::Sub,-1),"disable paused");wait(380);snap(L"pause-off");
        expect(e.select(TrackKind::Sub,a),"primary paused");wait(420);snap(L"pause-primary");
        e.pause(false);wait(130);
        expect(e.select(TrackKind::Sub,a),"primary subtitle");
        expect(e.seek(7200),"seek");wait(560);snap(L"seek");
        s.set(P::subDelay,500);s.set(P::audioDelay,-350);e.delays(s);
        expect(e.api.v_video_get_spu_delay(e.mp)==500000,"subtitle delay");
        expect(e.api.v_audio_get_delay(e.mp)==-350000,"audio delay");
        e.preset(2,s);expect(e.eq(s),"equalizer");
        expect(e.rate(150),"speed");
        e.pause(true);expect(until([&]{return e.state()==libvlc_Paused;}),"pause");wait(300);
        auto pausedTime=e.position();wait(350);expect(e.position()==pausedTime,"position stable");
        e.seek(3500);wait(400);snap(L"paused");
        e.pause(false);expect(until([&]{return e.state()==libvlc_Playing;}),"resume");
        e.stop();g.frame.Reset();s.reset();s.set(P::hwDecode,0);s.set(P::subColor,1);s.set(P::subBold,1);s.set(P::subSize,3);s.set(P::subBack,45);
        expect(e.open(file.wstring(),s),"software decoder");
        expect(until([&]{return e.state()==libvlc_Playing&&e.length()>0;}),"software playing");
        e.applyRunning(s);e.seek(2000);wait(600);snap(L"style");
        e.stop();g.frame.Reset();s.reset();s.set(P::subAuto,0);
        expect(e.open(file.wstring(),s),"external manual");
        expect(until([&]{return e.state()==libvlc_Playing&&e.length()>0;}),"manual playing");e.applyRunning(s);wait(320);
        fs::path subtitle=file;subtitle.replace_extension(L".srt");
        expect(e.addSlave(subtitle.wstring()),"attach external subtitle");
        expect(until([&]{return e.selected(TrackKind::Sub)>=0;}),"manual selected");
        wait(450);snap(L"manual");
        e.stop();
        Thumbnails thumbs;thumbs.start(&e,nullptr);
        thumbs.request(file.wstring(),true);
        std::deque<PreviewData> pictures;
        expect(until([&]{pictures=thumbs.poll();return !pictures.empty();}),"thumbnail arrived");
        expect(!pictures.empty()&&!pictures[0].pixels.empty()&&pictures[0].duration>0,"thumbnail decoded");
        thumbs.finish();
        ExportJob job;
        for(int i=0;i<3;i++){
            fs::path to=out/(i==0?L"próba filmu.mp4":i==1?L"próba audio.mp3":L"próba dźwięku.wav");
            expect(job.start(e,file,to,i),"conversion started");
            if(job.active()){expect(until([&]{return job.update();},30000),"conversion ended");}
            log<<"export "<<i<<" "<<utf8(job.error)<<" "<<utf8(job.temp.wstring())<<"\n";
            expect(job.complete&&fs::is_regular_file(to)&&fs::file_size(to)>128,"conversion saved");
            if(job.complete){
                expect(e.open(to.wstring(),s),"reopen");
                expect(until([&]{return e.state()==libvlc_Playing&&e.length()>1000;}),"converted file plays");
                auto meta=e.info();log<<"codec "<<utf8(meta.audioCodec)<<" "<<utf8(meta.videoCodec)<<" length "<<e.length()<<"\n";
                expect(meta.channels>0&&(i||meta.w>0),"tracks valid");e.stop();
            }
        }
        log<<(ok?"RESULT PASS":"RESULT FAIL")<<"\n";return ok?0:1;
    }catch(std::exception &ex){log<<"EXCEPTION "<<ex.what()<<"\n";return 2;}
}
