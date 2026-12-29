    wstring exportExtension()const{return conversion==0?L".mp4":conversion==1?L".mp3":L".wav";}
    void dialogFooter(Box b,wstring_view label,bool valid=true,Key key=A::Accept){
        button(A::Cancel,{b.x+20,b.b()-54,106,34},L"Anuluj");
        button(key,{b.r()-176,b.b()-54,156,34},label,true,valid);
    }
    void paintNetwork(Box b){
        auto& g=graphics();drawChrome(b,L"Otwórz strumień sieciowy",true,true);
        Box r=b.pad(21,0);float y=b.y+68;
        g.text(L"Adresy sieciowe",{r.x,y,r.w,30},16,0xd4d4d4);
        g.text(prefs[P::allowNetwork]?L"Wpisz po jednym adresie w każdym wierszu.":L"Strumienie są wyłączone w preferencjach.",{r.x,y+30,r.w,27},14,0x939393);
        float h=clamp(b.h-344,62.f,192.f);
        editor(Field::URL,{r.x,y+67,r.w,h},L"https://…",0,true);y+=h+83;
        separator({r.x,y,r.w,1});
        g.text(L"Nazwa listy w tej sesji (opcjonalna)",{r.x,y+9,r.w,32},15,0xcacaca);
        editor(Field::StreamTitle,{r.x,y+48,r.w,34},L"Nazwa strumienia");
        if(b.h>520)g.text(L"Obsługiwane źródła   ·   HTTP(S), RTSP, RTMP, RTP, UDP, MMS, SRT i FTP",{r.x,y+96,r.w,28},13,0x929292);
        dialogFooter(b,L"Odtwórz",prefs[P::allowNetwork]&&!trim(input(Field::URL).text).empty());
    }
    void paintDisc(Box b){
        auto& g=graphics();drawChrome(b,L"Otwórz płytę",true,true);
        Box r=b.pad(24,0);float y=b.y+73;
        g.text(L"Typ płyty",{r.x,y,r.w,28},16,0xd9d9d9);y+=40;
        const wchar_t* labels[]={L"DVD",L"Blu-ray",L"Audio CD"};
        for(int i=0;i<3;i++)button({A::DiscType,i},{r.x+i*r.w/3,y,r.w/3-6,37},labels[i],i==discMode);
        y+=76;g.text(L"Napęd optyczny",{r.x,y,r.w,27},15,0xbfbfbf);
        combo(A::DiscDrive,{r.x,y+39,r.w-59,36},optical.empty()?L"Nie wykryto napędu":optical[drive].wstring(),!optical.empty());
        glyphButton(A::Disc,{r.r()-43,y+39,36,36},0xe72c,L"Odśwież");
        dialogFooter(b,L"Odtwórz",!optical.empty());
    }
    void paintCapture(Box b){
        auto& g=graphics();drawChrome(b,L"Urządzenie przechwytujące",true,true);
        Box r=b.pad(22,0);float y=b.y+64;
        g.text(L"Podgląd z kamery   ·   DirectShow",{r.x,y,r.w,34},17,0xe3e3e3);
        g.text(L"Podgląd uruchomi się dopiero po kliknięciu przycisku na dole.",{r.x,y+37,r.w,24},14,0xb4b4b4);
        y+=82;
        g.text(L"Nazwa kamery",{r.x,y,r.w,26},14,0xababab);
        editor(Field::CaptureDevice,{r.x,y+30,r.w,35},L"Domyślna kamera systemu");
        g.text(L"Nazwa mikrofonu (opcjonalna)",{r.x,y+84,r.w,26},14,0xababab);
        editor(Field::CaptureMic,{r.x,y+114,r.w,35},L"Bez mikrofonu");
        if(b.h>410)g.text(L"Aby zakończyć podgląd, naciśnij S.",{r.x,y+172,r.w,27},13,0x959595);
        dialogFooter(b,L"Uruchom podgląd");
    }
    void paintConvert(Box b){
        auto& g=graphics();drawChrome(b,L"Konwertuj plik",true,true);
        Box r=b.pad(22,0);
        bool enabled=!exportJob.active();float y=b.y+63;
        auto fileField=[&](wstring label,const fs::path& path,Purpose purpose){
            g.text(label,{r.x,y,r.w,26},14,0xc9c9c9);
            Box f{r.x,y+31,r.w-132,34};g.fill(f,0x090909,5);
            g.text(path.empty()?L"Wybierz plik":path.wstring(),f.pad(12,0),14,0xb4b4b4);
            button({A::Browse,int(purpose)},{r.r()-119,y+31,119,34},L"Przeglądaj…",false,enabled);
            y+=83;
        };
        fileField(L"Plik wejściowy",convertInput,Purpose::ConvertSource);
        const wchar_t* formats[]={L"MP4   ·   H.264 + AAC",L"MP3   ·   192 kb/s",L"WAV   ·   PCM 48 kHz"};
        g.text(L"Format wynikowy",{r.x,y,r.w,26},14,0xc9c9c9);
        combo(A::Format,{r.x,y+31,r.w,34},formats[conversion],enabled);y+=83;
        fileField(L"Plik wynikowy",convertOutput,Purpose::ConvertDest);
        if(exportJob.active()||exportJob.complete){
            g.fill({r.x,y,r.w,12},0x090909,4);g.fill({r.x,y,r.w*exportJob.progress,12},accent,4);
            g.text(exportJob.complete?L"Zapisano plik":L"Konwertowanie   "+number(100*exportJob.progress,0)+L"%",{r.x,y+16,r.w,26},14,0xbdbdbd);
        }else if(!exportJob.error.empty())g.text(exportJob.error,{r.x,y,r.w,29},14,accent);
        if(exportJob.active()){
            button(A::CancelExport,{r.x,b.b()-54,150,34},L"Przerwij");
            button(A::ClosePanel,{r.r()-140,b.b()-54,140,34},L"W tle",true);
        }else dialogFooter(b,L"Konwertuj",!convertInput.empty()&&!convertOutput.empty());
    }
    void paintInfo(Box b){
        auto& g=graphics();drawChrome(b,L"Informacje o multimediach");
        auto stats=engine.stats();
        auto vals=vector<std::pair<wstring,wstring>>{
            {L"Plik",current()?fileTitle():L"—"},
            {L"Czas trwania",duration>0?timestamp(duration,true):L"—"},
            {L"Kodek obrazu",info.videoCodec},{L"Wymiary",info.w?to_wstring(info.w)+L" × "+to_wstring(info.h)+L" px":L"—"},
            {L"Liczba klatek na sekundę",info.fps>0?number(info.fps,2):L"—"},
            {L"Kodek dźwięku",info.audioCodec},
            {L"Dźwięk",info.channels?to_wstring(info.channels)+L" kan.  ·  "+to_wstring(info.sampleRate)+L" Hz":L"—"},
            {L"Zdekodowane klatki",to_wstring(stats.i_decoded_video)},
            {L"Wyświetlone klatki",to_wstring(stats.i_displayed_pictures)},
            {L"Pominięte klatki",to_wstring(stats.i_lost_pictures)},
            {L"Silnik",L"libVLC "+engine.api.version()}
        };
        Box area{b.x+20,b.y+64,b.w-40,b.h-86};
        float y=beginScroll(Scroll::Content,area,vals.size()*42.f);
        for(auto& [label,value]:vals){
            g.text(label,{area.x+7,y,area.w*.43f,42},14,0x999999);
            g.text(value.empty()?L"—":value,{area.x+area.w*.43f,y,area.w*.57f-14,42},14,0xe0e0e0,Right);
            separator({area.x,y+41,area.w-9,1});y+=42;
        }
        endScroll(Scroll::Content);
    }
    void paintHelp(Box b) {
        auto& g=graphics();drawChrome(b,L"Skróty klawiaturowe",true,true);
        g.fill({b.x,b.y+45,b.w,51},0x090909);
        editor(Field::HelpSearch,{b.x+10,b.y+53,b.w-211,34},L"Szukaj skrótu",0xe721);
        button(A::ResetKeys,{b.r()-188,b.y+53,178,34},L"Przywróć domyślne");
        auto query=lower(trim(input(Field::HelpSearch).text));
        Box r{b.x+22,b.y+102,b.w-44,b.h-178};
        g.text(L"Działanie",{r.x,r.y,r.w*.45f,35},13,0x969696);
        g.text(L"Skrót w odtwarzaczu",{r.x+r.w*.5f,r.y,r.w*.5f-9,35},13,0x969696,Center);
        separator({r.x,r.y+38,r.w,1});
        Box list{r.x,r.y+42,r.w,r.h-42};
        vector<int> visibleKeys;float content=0;wstring group;
        for(int i=0;i<int(keys.size());++i){
            auto& o=keys[i];
            if(!query.empty()&&lower(o.name+L" "+o.key.label()+L" "+o.group).find(query)==wstring::npos)continue;
            if(o.group!=group){group=o.group;content+=51;}
            visibleKeys.push_back(i);content+=46;
        }
        float y=beginScroll(Scroll::Content,list,content);group.clear();
        for(int i:visibleKeys){
            auto& o=keys[i];
            if(o.group!=group){group=o.group;g.text(group,{r.x,y,r.w,51},15,0xc4c4c4,Left,500);y+=51;}
            if(y+45>=list.y&&y<list.b()){
                g.text(o.name,{r.x+3,y,r.w*.49f,46},14,0xc5c5c5);
                Box item{r.x+r.w*.5f,y+6,r.w*.5f-12,34};
                Key key{A::EditKey,i};hit(key,item,L"Kliknij, a następnie naciśnij nowy skrót");
                g.fill(item,0x090909,5);if(recordingKey==i||hot==key)g.stroke(item,accent,5,.85f);
                g.text(recordingKey==i?L"Naciśnij klawisze…":o.key.label(),item.pad(22,0),14,0xdedede,Center);
                g.glyph(0xe70f,{item.r()-32,item.y,27,34},14,0x868686);
            }
            y+=46;if(y>=list.b())break;
        }
        endScroll(Scroll::Content);
        g.text(recordingKey<0?L"Kliknij skrót, aby go zmienić.":L"Esc anuluje zmianę. Delete usuwa skrót.",{b.x+22,b.b()-54,b.w-196,34},13,0xa0a0a0);
        button(A::ClosePanel,{b.r()-132,b.b()-54,112,34},L"Gotowe",true);
    }
    void paintMatch(Box b){
        auto& g=graphics();drawChrome(b,L"Dopasuj napisy do kolejki");
        g.fill({b.x,b.y+48,b.w,49},0x090909);
        g.text(L"Z kolejki",{b.x+20,b.y+53,183,35},14,0xc2c2c2);
        button(A::StartMatch,{b.x+197,b.y+53,183,35},L"Wybierz folder…",false,true,0xe8b7);
        g.text(importDir.wstring(),{b.x+400,b.y+53,b.w-420,35},13,0xaaabaa);
        Box body{b.x+20,b.y+113,b.w-40,b.h-192};float y=beginScroll(Scroll::Content,body,matches.size()*42.f);
        if(matches.empty())g.text(L"Nie znaleziono pasujących nazw plików.",body,15,0x979797,Center);
        bool checked=false;
        for(int i=0;i<int(matches.size());i++,y+=42){
            auto& m=matches[i];if(!queue.valid(m.index))continue;
            checked|=m.enabled;
            if(y+42<body.y||y>body.b())continue;
            Box row{body.x,y,body.w-12,40};react({A::ApproveMatch,i},row);
            g.glyph(0xe8b2,{row.x,row.y,34,40},17,0xa3a3a3);
            g.text(queue.items[m.index].name,{row.x+42,y,row.w*.40f-42,40},14,0xbdbdbd);
            for(float x=row.x+row.w*.414f;x<row.x+row.w*.52f;x+=10)g.fill({x,y+20,5,1},0x393939);
            g.glyph(0xe7f0,{row.x+row.w*.535f,y,28,40},16,0x999999);
            g.text(displayName(m.subtitle),{row.x+row.w*.535f+34,y,row.w*.465f-70,40},14,0xc3c3c3);
            if(m.enabled)g.checkmark({row.r()-33,y,32,40},accent);
        }
        endScroll(Scroll::Content);dialogFooter(b,L"Zastosuj",checked);
    }
    void paintPlaylist(Box b){
        auto& g=graphics();drawChrome(b,L"Nowa lista odtwarzania",true,true);
        auto r=b.pad(22,0);float y=b.y+75;
        g.text(L"Nazwa listy",{r.x,y,r.w,24},16,0xdedede);
        editor(Field::PlaylistName,{r.x,y+35,r.w,35},L"Moja lista");y+=91;
        separator({r.x,y,r.w,1});y+=13;
        g.text(L"Pliki   ·   "+to_wstring(playlistFiles.size()),{r.x,y,r.w-215,38},15,0xcecece);
        button({A::Browse,int(Purpose::Enqueue)},{r.r()-185,y,185,34},L"Dodaj pliki…",false,true,0xe710);y+=50;
        Box panel{r.x,y,r.w,b.b()-y-78};g.fill(panel,0x0b0b0b,5);
        float top=beginScroll(Scroll::Content,panel.pad(5),playlistFiles.size()*38.f);
        if(playlistFiles.empty())g.text(L"Przeciągnij pliki tutaj lub kliknij „Dodaj pliki”.",panel,14,0x9b9b9b,Center);
        for(int i=0;i<int(playlistFiles.size());i++){
            Box item{panel.x+12,top+i*38,panel.w-24,36};if(item.y>panel.b())break;
            if(item.b()<panel.y)continue;
            g.text(displayName(playlistFiles[i]),{item.x,item.y,item.w-45,item.h},14,0xbfbfbf);
            glyphButton({A::Remove,i,1},{item.r()-32,item.y+2,30,30},0xe711,L"Usuń z listy",13);
        }
        endScroll(Scroll::Content);dialogFooter(b,L"Zapisz",!playlistFiles.empty()&&!trim(input(Field::PlaylistName).text).empty());
    }
    void paintOnboard(Box b){
        auto& g=graphics();g.shadow(b);g.fill(b,0x0e0e0e,14);
        float w=min(596.f,b.w-85);float k=clamp(b.h/760.f,.48f,1.f);
        if(onboarding==0){
            float cy=b.cy()-30*k;
            cone({b.cx()-59*k,b.y+119*k,118*k,133*k},accent);
            g.text(L"Witaj w Betterer Player",{b.x+10,cy-68*k,b.w-20,48*k},clamp(32*k,20.f,32.f),0xf0f0f0,Center);
            Box line{b.cx()-w/2,cy+12*k,w,30};
            g.text(L"Odtwarzaj filmy i muzykę za pomocą silnika VLC.",line,k<.7f?14.f:16.f,0xb7b7b7);
            g.text(L"Wybierz folder, od którego chcesz zacząć przeglądanie biblioteki.",line.move(0,28*k+3),k<.7f?13.f:16.f,0xb7b7b7);
            float y=cy+130*k;
            Box folder{line.x,y,w-129,35};g.fill(folder,0x080808,4);g.stroke(folder,0x282828,4);
            g.text(homeDir.wstring(),folder.pad(10,0),14,0xbebebe);
            button({A::SetRoot,0},{line.r()-119,y,119,35},L"Przeglądaj…");
        }else{
            Box preview=b.pad(17,18);preview.h-=89;
            g.fill(preview,0x090909,6);
            g.fill({preview.x,preview.y,preview.w,27},0x1b1b1b,5);
            g.icon("title-logo",{preview.x+4,preview.y,27,27},1,.72f);
            g.text(L"Wybierz motyw i kolor akcentu",{preview.x+10,preview.y+preview.h*.21f,preview.w-20,42},k<.7f?20.f:26.f,0xe5e5e5,Center);
            float spacing=min(155.f,preview.w/4);
            float sz=min(100.f,preview.h*.2f);
            for(int i=0;i<3;i++){
                int id=i==0?1:i==1?0:2;
                Box box=preview.center(sz,sz).move((i-1)*spacing,20);
                hit({A::Theme,id},box.pad(-12));
                g.raw(box,i==1?0x242424:0xd9d9d9,11);
                if(i==2){bool l=g.light;g.light=false;g.poly({{box.x,box.y},{box.r()-15,box.b()},{box.x,box.b()}},0x252525);g.light=l;}
                if(prefs[P::theme]==id)g.stroke(box.pad(-9),accent,15,1,3);
                g.text(optionLabel(P::theme,id),{box.x-20,box.b()+17,box.w+40,28},15,0xcacaca,Center);
            }
            Box bar{preview.x,preview.b()-32,preview.w,32};
            g.fill(bar,0x1b1b1b);g.icon("prev",{bar.x+7,bar.y,28,32},1,.7f);
            g.fill({bar.x+36,bar.y+7,39,19},accent,4);g.glyph(0xe768,{bar.x+36,bar.y+7,39,19},11,0x151515);
            g.fill({bar.x+93,bar.y+7,bar.w-126,19},0x080808,4);
            g.fill({bar.x+95,bar.y+9,bar.w*.22f,15},accent,3,.32f);g.fill({bar.x+93+bar.w*.22f,bar.y+9,6,15},accent,3);
            colors({b.x+22,b.b()-91,min(711.f,b.w-315),56},true);
        }
        if(!onboarding)button(A::Skip,{b.x+26,b.b()-77,120,34},L"Pomiń");
        else button(A::WelcomeBack,{b.r()-269,b.b()-77,106,34},L"Wstecz");
        Box next{b.r()-153,b.b()-77,116,34};
        hit(A::WelcomeNext,next);g.raw(next,accent,5);
        bool prev=g.light;g.light=false;g.text(onboarding?L"Gotowe":L"Dalej",next,14,0x101010,Center,600);g.light=prev;
        glyphButton(A::Skip,{b.r()-44,b.y+5,35,35},0xe711,L"Pomiń",14);
    }
    void paintDialog(Box b){
        auto& g=graphics();
        switch(ui.panel){
            case Panel::Network:paintNetwork(b);break;
            case Panel::Disc:paintDisc(b);break;
            case Panel::Capture:paintCapture(b);break;
            case Panel::Convert:paintConvert(b);break;
            case Panel::Help:paintHelp(b);break;
            case Panel::Info:paintInfo(b);break;
            case Panel::Match:paintMatch(b);break;
            case Panel::Playlist:paintPlaylist(b);break;
            case Panel::Onboard:paintOnboard(b);break;
            case Panel::Confirm:
                drawChrome(b,prompt.title);
                g.text(prompt.message,{b.x+20,b.y+68,b.w-40,30},15,0xe3e3e3);
                g.text(prompt.detail,{b.x+20,b.y+108,b.w-40,26},13,0xaaa9a8);
                dialogFooter(b,prompt.accept,true,A::Confirm);break;
            case Panel::Jump:
                drawChrome(b,L"Przejdź do czasu");
                g.text(L"Czas   ·   godziny, minuty, sekundy",{b.x+20,b.y+65,b.w-40,28},14,0xbebebe);
                editor(Field::Jump,{b.x+20,b.y+104,b.w-40,35},L"00:00:00",0xe823);
                dialogFooter(b,L"Przejdź",duration>0);break;
            case Panel::About:{
                drawChrome(b,L"O programie");
                float k=b.h/472.f;
                cone({b.cx()-39*k,b.y+73*k,78*k,92*k},accent);
                g.text(L"Betterer Player",{b.x,b.y+180*k,b.w,36*k},24*k,0xf2f2f2,Center,600);
                g.text(L"1.0   ·   libVLC "+engine.api.version(),{b.x,b.y+222*k,b.w,27*k},14,0xacacac,Center);
                separator({b.x+43,b.y+271*k,b.w-86,1});
                g.text(L"VLC Redesign   ·   Juxtopposed   ·   CC BY 4.0",{b.x,b.y+293*k,b.w,29*k},14,0xc6c6c6,Center);
                g.text(L"ShockGlass   ·   Shock, tweak-ui i GPUI",{b.x,b.y+326*k,b.w,29*k},14,0xc6c6c6,Center);
                g.text(L"Niezależny odtwarzacz korzystający z bibliotek VideoLAN.",{b.x,b.y+363*k,b.w,26*k},13,0x929292,Center);
                button(A::ClosePanel,{b.cx()-60,b.b()-55,120,34},L"Zamknij",true);break;
            }
            default:break;
        }
    }
    void acceptDialog(){
        switch(ui.panel){
            case Panel::Browse:acceptBrowser();break;
            case Panel::Network:{
                std::wistringstream stream(input(Field::URL).text);wstring line;vector<wstring> links;
                if(!prefs[P::allowNetwork]){notify(L"Włącz strumienie w preferencjach.",true);return;}
                while(std::getline(stream,line)){
                    line=trim(line);if(line.empty())continue;
                    if(!streamURL(line)){notify(L"Sprawdź format adresu strumienia.",true);return;}
                    links.push_back(line);
                }
                if(links.empty())return;
                networkItems=links;hidePanel(true);loadPaths(links,false,true);
                auto name=trim(input(Field::StreamTitle).text);if(!name.empty()&&current())current()->name=name;
                if(nav==Nav::Streams)refreshSide();
                break;
            }
            case Panel::Capture:
                hidePanel(true);stopPlayback();queue.clear();queue.add({L"dshow://"});queue.items[0].name=L"Podgląd z kamery";playIndex(0,-1,false,false);break;
            case Panel::Disc:{
                if(optical.empty())return;
                wstring url=discMode==0?L"dvd:///":discMode==1?L"bluray:///":L"cdda:///";
                url+=optical[drive].root_name().wstring()+L"/";hidePanel(true);loadPaths({url},false,true);break;
            }
            case Panel::Convert:
                if(!exportJob.start(engine,convertInput,convertOutput,conversion))notify(exportJob.error,true);
                else notify(L"Rozpoczęto konwersję.");break;
            case Panel::Jump:{
                auto raw=trim(input(Field::Jump).text);std::wistringstream parts(raw);wstring word;
                i64 seconds=0;int n=0;
                while(std::getline(parts,word,L':')){
                    if(word.empty()||word.size()>6||word.find_first_not_of(L"0123456789")!=wstring::npos||++n>3){notify(L"Wpisz czas w formacie 00:00:00.",true);return;}
                    int value=_wtoi(word.c_str());
                    if(n>1&&value>59){notify(L"Minuty i sekundy mają zakres od 0 do 59.",true);return;}
                    seconds=seconds*60+value;
                }
                if(n&&duration>0){seekTo(seconds*1000);hidePanel();}break;
            }
            case Panel::Match:{
                int added=0;
                for(auto& row:matches)if(row.enabled&&queue.valid(row.index)){
                    auto& item=queue.items[row.index];
                    if(row.index==queue.index&&active())applySub(row.subtitle);
                    else if(std::find(item.subtitles.begin(),item.subtitles.end(),row.subtitle)==item.subtitles.end())item.subtitles.push_back(row.subtitle);
                    ++added;
                }
                hidePanel();notify(L"Dopasowane pliki   ·   "+to_wstring(added));break;
            }
            case Panel::Playlist:{
                auto name=trim(input(Field::PlaylistName).text);
                if(name.empty()||name.find_first_of(L"<>:\"/\\|?*")!=wstring::npos||name.size()>160){notify(L"Podaj poprawną nazwę listy.",true);return;}
                if(playlistFiles.empty()){notify(L"Dodaj przynajmniej jeden plik.",true);return;}
                auto dir=prefs.dir/L"Playlists";std::error_code ec;fs::create_directories(dir,ec);
                if(ec||!saveList(dir/(name+L".m3u8"),playlistFiles)){notify(L"Nie można zapisać listy. Spróbuj innej nazwy.",true);return;}
                hidePanel(true);if(!sideOpen)toggleSide(true);selectNav(Nav::Lists);notify(L"Zapisano listę.");break;
            }
            default:break;
        }
    }
