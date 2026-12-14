use crate::layout::Block;
use crate::layout::List;
use crate::layout::PageSpec;
use crate::layout::Table;

const KO_MIXED: &[Block] = &[
    Block::Title("2026년 1분기 서비스 운영 보고서"),
    Block::Paragraph(
        "이 문서는 2026년 1월부터 3월까지 운영한 문서 변환 서비스의 현황을 정리한 보고서입니다. 이 기간에 서비스는 PDF 파일 약 12만 건과 DOCX 파일 약 4만 건을 처리했으며, 평균 처리 시간은 페이지당 1.8초였습니다.",
    ),
    Block::Paragraph(
        "스캔 문서의 비중이 지난 분기보다 늘어나면서 OCR 처리 요청도 함께 증가했습니다. 전체 요청 가운데 스캔 문서는 31퍼센트였고, 이 중 기울어진 페이지가 8퍼센트를 차지했습니다. 기울기 보정 단계를 추가한 뒤에는 인식 실패 건수가 눈에 띄게 줄었습니다.",
    ),
    Block::Paragraph(
        "서버 운영 측면에서는 메모리 사용량을 낮추는 작업을 우선했습니다. 한 페이지를 읽을 때 사용하는 최대 힙 메모리를 20MB 이하로 유지하는 것을 목표로 정했고, 이를 확인하는 테스트를 CI에 넣었습니다. API 응답 시간의 95번째 백분위수는 420ms로 목표인 500ms 안에 들어왔습니다.",
    ),
    Block::Title("다음 분기 계획"),
    Block::Paragraph(
        "다음 분기에는 표가 많은 문서의 인식 품질을 높이는 데 집중합니다. 특히 선이 없는 표와 두 단으로 나뉜 문서에서 읽는 순서가 바뀌는 문제를 먼저 해결할 예정입니다. 또한 Windows와 macOS, Linux에서 같은 결과가 나오는지 매주 점검하겠습니다.",
    ),
    Block::Paragraph(
        "문의 사항은 운영팀 이메일 ops-team@example.com 으로 보내 주시기 바랍니다. 보고서의 수치는 2026년 4월 3일 기준이며, 이후 변경될 수 있습니다.",
    ),
];

const KO_TWO_COLUMNS_HEADER: &[Block] = &[Block::Title("도서관 이용 안내")];

const KO_TWO_COLUMNS_LEFT: &[Block] = &[
    Block::Paragraph(
        "우리 도서관은 지역 주민 누구나 이용할 수 있는 공공 도서관입니다. 처음 방문하시는 분은 신분증을 가지고 안내 데스크에서 회원증을 발급받으시기 바랍니다. 회원증은 무료로 발급되며, 발급 즉시 대출이 가능합니다.",
    ),
    Block::Paragraph(
        "한 사람이 한 번에 빌릴 수 있는 책은 다섯 권이고, 대출 기간은 열나흘입니다. 반납 기한이 지나면 지난 일수만큼 새로운 대출이 정지되니 기한을 꼭 지켜 주시기 바랍니다. 인터넷으로 한 번 연장할 수 있습니다.",
    ),
    Block::Paragraph(
        "열람실에서는 조용히 해 주시고, 휴대전화는 진동으로 바꾸어 주시기 바랍니다. 음식물은 지정된 휴게 공간에서만 드실 수 있습니다.",
    ),
];

const KO_TWO_COLUMNS_RIGHT: &[Block] = &[
    Block::Paragraph(
        "평일에는 오전 아홉 시부터 저녁 여덟 시까지 문을 엽니다. 토요일과 일요일에는 오후 여섯 시에 닫으며, 매월 첫째 월요일과 공휴일은 쉽니다. 시험 기간에는 열람실을 밤 열 시까지 연장하여 운영합니다.",
    ),
    Block::Paragraph(
        "찾으시는 책이 없을 때에는 다른 도서관의 책을 빌려 드리는 상호대차 서비스를 신청하실 수 있습니다. 신청 후 보통 사흘 안에 도착하며, 도착하면 문자 메시지로 알려 드립니다.",
    ),
    Block::Paragraph(
        "어린이 자료실에서는 매주 토요일 오전 열 시에 그림책 읽어 주기 시간을 가집니다. 참가를 원하시는 분은 별도의 신청 없이 오시면 됩니다. 그 밖의 궁금한 점은 안내 데스크로 문의해 주시기 바랍니다.",
    ),
];

const KO_TABLES: &[Block] = &[
    Block::Title("연구 과제 추진 현황"),
    Block::Paragraph(
        "아래 표는 올해 추진 중인 과제의 담당자와 기한, 진행 상태를 정리한 것입니다. 모든 과제는 월말에 점검하며, 지연된 과제는 원인과 대책을 함께 보고합니다.",
    ),
    Block::Table(Table {
        ruled: true,
        widths: &[4, 2, 2, 2],
        rows: &[
            &["과제명", "담당", "기한", "상태"],
            &["문서 인식 정확도 개선", "김민준", "6월 30일", "진행 중"],
            &["표 구조 분석 기능 개발", "이서연", "8월 15일", "진행 중"],
            &["메모리 사용량 측정 도구", "박지호", "5월 20일", "완료"],
            &["사용자 설명서 작성", "최유진", "9월 10일", "대기"],
        ],
    }),
    Block::Paragraph(
        "다음 표는 부서별 예산 집행 내역입니다. 단위는 만 원이며, 집행률은 배정액 대비 지출액의 비율입니다.",
    ),
    Block::Table(Table {
        ruled: false,
        widths: &[3, 2, 2, 2],
        rows: &[
            &["부서", "배정액", "집행액", "집행률"],
            &["개발팀", "4,500", "3,120", "69퍼센트"],
            &["품질관리팀", "1,800", "1,260", "70퍼센트"],
            &["운영지원팀", "2,200", "1,980", "90퍼센트"],
            &["교육홍보팀", "900", "410", "46퍼센트"],
        ],
    }),
];

const KO_SMALL: &[Block] = &[
    Block::Title("개인정보 처리 방침"),
    Block::Paragraph(
        "제1조 목적. 이 방침은 회사가 제공하는 서비스를 이용하는 고객의 개인정보를 어떻게 모으고, 어떻게 쓰며, 어떻게 지키는지를 알리기 위해 만들었습니다. 회사는 관련 법령을 지키며, 고객의 개인정보를 소중하게 다루겠습니다.",
    ),
    Block::Paragraph(
        "제2조 수집하는 항목. 회사는 회원 가입과 서비스 제공에 꼭 필요한 최소한의 정보만 모읍니다. 필수 항목은 이름, 이메일 주소, 비밀번호이며, 선택 항목은 전화번호와 소속입니다. 서비스를 이용하는 과정에서 접속 기록과 기기 정보가 자동으로 만들어질 수 있습니다.",
    ),
    Block::Paragraph(
        "제3조 이용 목적. 모은 개인정보는 회원 확인, 서비스 제공, 문의 응답, 공지 전달에만 사용합니다. 고객이 따로 동의하지 않은 목적으로는 사용하지 않으며, 이용 목적이 바뀌면 미리 알리고 동의를 다시 받겠습니다.",
    ),
    Block::Paragraph(
        "제4조 보유 기간. 개인정보는 회원 탈퇴 즉시 지우는 것을 원칙으로 합니다. 다만 전자상거래 등의 법령에 따라 보관해야 하는 정보는 정해진 기간 동안 따로 보관한 뒤 지웁니다. 계약 또는 청약 철회에 관한 기록은 5년, 대금 결제에 관한 기록은 5년, 소비자 불만에 관한 기록은 3년 동안 보관합니다.",
    ),
    Block::Paragraph(
        "제5조 제3자 제공. 회사는 고객의 동의가 있거나 법령에 정해진 경우를 빼고는 개인정보를 다른 사람이나 회사에 주지 않습니다. 수사 기관이 법에서 정한 절차에 따라 요청하는 경우에는 필요한 범위에서 제공할 수 있으며, 이때에도 가능한 한 고객에게 알리겠습니다.",
    ),
    Block::Paragraph(
        "제6조 안전 조치. 회사는 개인정보를 암호화하여 저장하고, 접근 권한을 꼭 필요한 직원에게만 줍니다. 접근 기록은 1년 이상 보관하며, 외부에서 들어오려는 시도를 막기 위해 보안 장비를 운영합니다. 직원에게는 해마다 개인정보 보호 교육을 합니다.",
    ),
    Block::Paragraph(
        "제7조 고객의 권리. 고객은 언제든지 자신의 개인정보를 열람하고, 고치고, 지워 달라고 요청할 수 있습니다. 요청은 서비스 안의 설정 화면이나 이메일로 하실 수 있으며, 회사는 요청을 받은 날부터 10일 안에 처리 결과를 알려 드립니다.",
    ),
    Block::Paragraph(
        "제8조 방침의 변경. 이 방침을 바꿀 때에는 시행하기 7일 전부터 서비스 공지로 알립니다. 고객에게 불리한 변경은 30일 전에 알리고 따로 동의를 받습니다. 이 방침은 2026년 3월 1일부터 시행합니다.",
    ),
];

const KO_MINUTES: &[Block] = &[
    Block::Title("제12차 운영위원회 회의록"),
    Block::Paragraph(
        "일시는 2026년 2월 12일 목요일 오후 2시이고, 장소는 본관 3층 회의실입니다. 위원 아홉 명 가운데 일곱 명이 참석하여 성원이 되었습니다.",
    ),
    Block::Paragraph(
        "첫째 안건은 지난 회의록 승인이었습니다. 위원들은 내용을 검토한 뒤 이의 없이 승인하였습니다.",
    ),
    Block::Paragraph(
        "둘째 안건은 신규 장비 도입이었습니다. 담당자가 견적서 세 건을 비교하여 설명하였고, 위원들은 가격보다 유지 보수 조건이 중요하다는 데 뜻을 모았습니다. 논의 끝에 두 번째 업체를 선정하되 계약 전에 납품 일정을 다시 확인하기로 하였습니다.",
    ),
    Block::Paragraph(
        "셋째 안건은 하반기 교육 계획이었습니다. 한 위원은 현장 직원이 참여하기 쉽도록 교육 시간을 오전으로 옮기자고 제안하였습니다. 이에 대해 다른 위원이 오전에는 업무가 몰린다고 의견을 내어 시간대는 설문 조사 후에 정하기로 하였습니다.",
    ),
    Block::Paragraph(
        "결정 사항. 신규 장비는 두 번째 업체로 진행한다. 교육 시간대는 3월 말까지 설문하여 정한다. 다음 회의는 3월 12일 같은 시간에 연다.",
    ),
    Block::Paragraph(
        "이상으로 회의를 마쳤으며, 회의록은 간사가 작성하여 위원 전원에게 보내기로 하였습니다.",
    ),
];

const ZH_HANS: &[Block] = &[
    Block::Title("关于调整办公系统维护时间的通知"),
    Block::Paragraph(
        "各部门同事：为了保证办公系统稳定运行，信息中心决定调整每月例行维护的时间。从二〇二六年四月起，维护时间由每月最后一个星期五的晚上八点，改为每月第二个星期六的凌晨一点至五点。",
    ),
    Block::Paragraph(
        "维护期间，邮件系统、文件共享平台和考勤系统将暂时无法使用。请各位同事在维护开始前保存好正在编辑的文件，并及时退出系统，以免数据丢失。如果有紧急事项需要在维护期间处理，请提前三天向信息中心提出申请。",
    ),
    Block::Paragraph(
        "这次调整是根据去年的使用情况做出的。数据显示，周五晚上仍有不少同事在加班使用系统，而周六凌晨的访问量最低，对工作的影响最小。我们也会在维护结束后第一时间通过公告栏和邮件通知大家。",
    ),
    Block::Paragraph(
        "维护内容包括：更新系统补丁，清理过期的临时文件，检查数据备份是否完整，以及升级部分服务器的硬件。预计所有工作可以在四个小时内完成，如有延误，我们会另行通知。",
    ),
    Block::Paragraph(
        "给大家带来的不便，敬请谅解。如有疑问，请拨打信息中心服务电话 8800，或发送邮件至 help@example.com。",
    ),
    Block::Paragraph("信息中心　二〇二六年三月二十日"),
];

const ZH_HANT: &[Block] = &[
    Block::Title("線上服務使用條款"),
    Block::Paragraph(
        "第一條　適用範圍。本條款規範使用者使用本公司所提供之線上文件處理服務的權利與義務。使用者於註冊帳號或開始使用服務時，即視為已閱讀並同意本條款全部內容。",
    ),
    Block::Paragraph(
        "第二條　帳號管理。使用者應提供正確且完整的註冊資料，並妥善保管帳號與密碼。因使用者保管不當而造成的損失，由使用者自行負責。若發現帳號遭他人盜用，應立即通知本公司。",
    ),
    Block::Paragraph(
        "第三條　使用規範。使用者不得利用本服務從事違反法令或侵害他人權益之行為，包括上傳含有惡意程式的檔案、未經授權複製他人著作，以及干擾服務正常運作。本公司得視情節暫停或終止違規使用者的帳號。",
    ),
    Block::Paragraph(
        "第四條　資料保護。本公司依照個人資料保護法的規定處理使用者資料，並採取合理的技術與管理措施，防止資料遭到外洩、竄改或遺失。使用者上傳的文件僅用於提供服務，未經同意不會提供給第三人。",
    ),
    Block::Paragraph(
        "第五條　服務變更與中斷。本公司得因系統維護、設備更新或不可抗力的因素，暫時中斷全部或一部分的服務，並將盡可能於事前公告。服務內容如有重大變更，將於三十日前通知使用者。",
    ),
    Block::Paragraph(
        "第六條　條款修改。本公司得隨時修改本條款，修改後的條款公布於網站，自公布之日起生效。使用者於條款修改後繼續使用服務，視為接受修改後的內容。",
    ),
];

const JA_NOTICE: &[Block] = &[
    Block::Title("社内システム定期メンテナンスのお知らせ"),
    Block::Paragraph(
        "平素より社内システムをご利用いただき、ありがとうございます。下記のとおり、定期メンテナンスを実施いたしますので、お知らせいたします。作業中はシステムをご利用になれませんので、ご理解とご協力をお願いいたします。",
    ),
    Block::Paragraph(
        "実施日時は、二〇二六年四月十八日（土）の午前一時から午前五時までです。作業の進み具合によっては、終了時刻が前後することがあります。",
    ),
    Block::Paragraph(
        "対象となるのは、電子メール、勤怠管理、経費精算、ファイル共有の四つのシステムです。メンテナンス中は、これらのシステムにログインできません。作業前に、編集中のファイルを必ず保存してください。",
    ),
    Block::Paragraph(
        "今回の作業では、セキュリティ更新プログラムの適用と、古いデータの整理を行います。あわせて、バックアップが正しく取れているかどうかの確認も実施します。利用者の皆さまが操作方法を変える必要はありません。",
    ),
    Block::Paragraph(
        "メンテナンスが終わりましたら、社内の掲示板とメールでお知らせいたします。ご不明な点がございましたら、情報システム部の内線二三四五までお問い合わせください。",
    ),
    Block::Paragraph("情報システム部　二〇二六年三月二十五日"),
];

const EN_REPORT: &[Block] = &[
    Block::Title("Quarterly Operations Report"),
    Block::Paragraph(
        "This report summarizes the work of the operations team during the first quarter of 2026. It covers the volume of documents processed, the reliability of the service, and the plans for the quarter ahead.",
    ),
    Block::Paragraph(
        "The service handled about 160,000 documents between January and March, an increase of 18 percent over the previous quarter. Most of the growth came from scanned files, which now make up almost one third of all requests. The median time to read a page was 1.6 seconds, and 99 percent of pages finished in under 4 seconds.",
    ),
    Block::Paragraph(
        "Availability stayed above 99.9 percent in every month. There were two incidents. The first, on February 9, was caused by a full disk on a worker node and lasted 22 minutes. The second, on March 17, was a faulty configuration change that was rolled back within 9 minutes. Both have a written review, and the follow-up work is tracked in the team backlog.",
    ),
    Block::Title("Plans for the next quarter"),
    Block::Paragraph(
        "The team will focus on three goals. First, reduce the memory used for a single page so that the service can run on smaller machines. Second, improve the reading order of pages with several columns and tables. Third, add automatic checks that compare the output on every supported platform before a release.",
    ),
    Block::Paragraph(
        "Questions about this report can be sent to the operations team. The figures are as of April 3, 2026, and may be corrected in later editions.",
    ),
];

const KO_REPORT_HEADER: &[Block] = &[
    Block::Title("2025학년도 학생 상담 운영 결과"),
    Block::Paragraph(
        "이 글은 지난 학년도에 학교 상담실이 맡은 개별 상담과 집단 프로그램의 결과를 모아 적은 것입니다. 상담 건수는 분기마다 집계하였고, 만족도는 상담을 마친 학생이 직접 적은 설문을 바탕으로 계산하였습니다.",
    ),
    Block::Table(Table {
        ruled: true,
        widths: &[3, 2, 2, 3],
        rows: &[
            &["구분", "상담 건수", "참여 인원", "만족도"],
            &["개별 상담", "412", "187", "4.6점"],
            &["집단 프로그램", "58", "336", "4.4점"],
            &["학부모 상담", "129", "104", "4.7점"],
            &["진로 검사 해설", "76", "251", "4.2점"],
        ],
    }),
    Block::Title("분야별 상담 내용"),
];

const KO_REPORT_FIRST: &[Block] = &[
    Block::Paragraph(
        "학업과 진로에 관한 상담이 가장 많았습니다. 시험 기간에 접수가 몰려 평소보다 두 배가량 늘었고, 학생들은 공부 계획을 세우는 방법과 선택 과목을 고르는 기준을 주로 물었습니다.",
    ),
    Block::Paragraph(
        "상담 교사는 같은 질문이 반복되는 점을 살펴 짧은 안내 자료를 만들어 나누어 주었습니다.",
    ),
];

const KO_REPORT_SECOND: &[Block] = &[
    Block::Paragraph(
        "친구 관계와 학교 적응에 관한 상담은 학년 초에 집중되었습니다. 전학 온 학생과 새 학급에 낯선 학생에게는 담임 교사와 함께 점심시간 모임을 마련하여 서로 알아 가는 시간을 주었습니다.",
    ),
    Block::Paragraph(
        "모임에 나온 학생의 대부분이 한 달 안에 새로운 친구를 사귀었다고 답하였습니다.",
    ),
];

const KO_REPORT_THIRD: &[Block] = &[
    Block::Paragraph(
        "마음 건강과 관련한 상담은 정기 검진 결과를 받은 직후에 늘어났습니다. 도움이 더 필요한 학생은 보호자의 동의를 얻어 지역 센터와 이어 주었으며, 이어 준 뒤에도 상담실에서 한 달에 한 번 안부를 확인하였습니다.",
    ),
    Block::Paragraph("올해에는 상담실 이용 시간을 저녁까지 늘리는 방안을 검토하고 있습니다."),
];

const ZH_HANS_FORUM_LEFT: &[Block] = &[
    Block::Title("社区图书角开放说明"),
    Block::Paragraph(
        "为了方便居民就近阅读，社区在活动中心一楼设立了图书角。图书角里的书都是居民自愿捐赠的，内容涵盖文学、历史、生活常识和儿童读物，现有藏书约两千册。",
    ),
    Block::Paragraph(
        "借阅不收费用，凭身份证登记即可。每人一次最多借三本，借期为三十天，到期可以续借一次。归还时请把书放回原来的书架，并保持书页整洁。",
    ),
    Block::Paragraph(
        "如果您家里有不再需要的图书，欢迎捐赠。我们接收九成新以上的书籍，不接收过期的报刊和破损严重的书。捐书的居民可以在登记簿上留下姓名，也可以选择匿名。",
    ),
    Block::Paragraph(
        "每个月的最后一个星期日，图书角会举办读书分享会，由志愿者带领大家一起讨论一本书。欢迎各个年龄的居民前来参加。",
    ),
];

const ZH_HANS_FORUM_RIGHT: &[Block] = &[
    Block::Title("开放时间与服务"),
    Block::Table(Table {
        ruled: true,
        widths: &[2, 3],
        rows: &[
            &["时间", "服务内容"],
            &["周一至周五", "上午九点至十一点半，开放借阅"],
            &["周六", "下午两点至五点，开放借阅"],
            &["周日", "下午三点，儿童故事会"],
            &["节假日", "闭馆休息"],
        ],
    }),
    Block::Paragraph(
        "上表中的时间如有变化，会提前一周张贴在活动中心的公告栏上。遇到天气恶劣的日子，图书角也可能临时关闭。",
    ),
    Block::Paragraph(
        "图书角由三位志愿者轮流值班。如果您愿意加入，每月只需要抽出半天时间，请到活动中心的服务台报名，我们会安排熟悉流程的老志愿者陪您上手。",
    ),
];

const JA_PLAN: &[Block] = &[
    Block::Title("町内清掃活動のご案内"),
    Block::Paragraph(
        "町内会では、毎年春と秋に地域の清掃活動を行っています。今年の春の活動について、次のとおりご案内いたします。お住まいの地域をきれいに保つため、多くの方のご参加をお待ちしております。",
    ),
    Block::Title("持ち物と服装"),
    Block::List(List {
        marker: "●",
        items: &[
            "動きやすい服装と、汚れてもよい靴でお越しください。",
            "軍手とごみ袋は町内会で用意しますので、持参する必要はありません。",
            "日差しが強い場合に備えて、帽子と飲み物をお持ちください。",
            "小さなお子さまは、保護者の方と一緒にご参加ください。",
        ],
    }),
    Block::Title("当日の流れ"),
    Block::List(List {
        marker: "●",
        items: &[
            "午前八時四十五分に、集会所の前に集まって受付をします。",
            "九時から班ごとに分かれて、決められた道路と公園を掃除します。",
            "十一時に集会所へ戻り、集めたごみを種類ごとに分けます。",
            "終了後、お茶とお菓子を用意しておりますので、ぜひご歓談ください。",
        ],
    }),
    Block::Paragraph(
        "雨天の場合は中止とし、翌週の同じ時間に延期します。中止の連絡は、前日の夕方に回覧板とメールでお知らせします。",
    ),
    Block::Paragraph(
        "ご不明な点は、町内会の事務局までお問い合わせください。皆さまのご協力をよろしくお願いいたします。",
    ),
];

const EN_DENSE: &[Block] = &[
    Block::Heading("Field notes on the survey of river crossings"),
    Block::Paragraph(
        "The survey covered thirty-one crossings along the lower valley, from the old stone bridge at the mill to the ferry landing near the estuary. Each site was visited twice, once in the dry weeks of late summer and once after the first autumn rains, so that the changes in water level could be compared on the same banks.",
    ),
    Block::Paragraph(
        "At every crossing the team recorded the width of the channel, the depth at three points, the material of the bed, and the condition of the structure. Wooden decks were checked for rot by tapping and by probing the joints, and iron fittings were examined for rust. Photographs were taken from both banks and from the middle of the span wherever it was safe to stand.",
    ),
    Block::Heading("Condition of the structures"),
    Block::Paragraph(
        "Nineteen of the crossings were found in good order, with only light wear on the surface. Seven needed minor repairs, mostly loose boards, worn handrails, and blocked drains at the approaches. Four showed damage that should be dealt with before the next flood season, including a cracked pier at the third bridge and a deck that had sagged by almost a hand's width. One footbridge was closed on the day of the visit because the steps at its far end had washed away.",
    ),
    Block::Paragraph(
        "The older masonry bridges had held up better than expected. Their arches were sound, and most of the trouble sat in the pointing between the stones, where water had worked its way in and frost had pushed the mortar out. The newer steel spans suffered from a different problem. Paint had flaked near the bearings, and the bare metal had begun to rust at the points where rainwater collects.",
    ),
    Block::Heading("Water levels and the bed"),
    Block::Paragraph(
        "Between the two visits the river rose by an average of forty centimetres, and by more than a metre at the narrowest gorge. At six sites the bed shifted noticeably, with gravel moving from the upstream side of a pier to the downstream side. Where the bed is made of fine silt, the foundations of the piers should be inspected again after every large flood, because scouring can leave them exposed without any sign on the surface.",
    ),
    Block::Paragraph(
        "Three fords are still used by farmers to move cattle in the dry season. They were crossed on foot to test the footing. The stones at two of them were firm and the depth stayed below the knee, but the third had a soft patch in the middle that could trap a young animal, and a warning marker has been placed on the bank.",
    ),
    Block::Heading("Recommendations"),
    Block::Paragraph(
        "The repairs on the four damaged structures should be scheduled first, starting with the cracked pier, because a failure there would cut off the road to the upper villages. The minor repairs can be done by the local crews during the winter months, when the water is low. A short checklist for annual inspections is attached, so that the next survey can compare its findings against the same measures.",
    ),
];

pub const SPECS: &[PageSpec] = &[
    PageSpec {
        name: "ko-mixed",
        font: "nanum-myeongjo",
        title_font: "nanum-gothic",
        body_pt: 11.0,
        header: &[],
        columns: &[KO_MIXED],
    },
    PageSpec {
        name: "ko-two-columns",
        font: "gowun-batang",
        title_font: "gowun-batang",
        body_pt: 11.0,
        header: KO_TWO_COLUMNS_HEADER,
        columns: &[KO_TWO_COLUMNS_LEFT, KO_TWO_COLUMNS_RIGHT],
    },
    PageSpec {
        name: "ko-tables",
        font: "nanum-gothic",
        title_font: "nanum-gothic",
        body_pt: 11.0,
        header: &[],
        columns: &[KO_TABLES],
    },
    PageSpec {
        name: "ko-small",
        font: "nanum-myeongjo",
        title_font: "nanum-gothic",
        body_pt: 9.0,
        header: &[],
        columns: &[KO_SMALL],
    },
    PageSpec {
        name: "ko-minutes",
        font: "nanum-gothic",
        title_font: "nanum-gothic",
        body_pt: 11.0,
        header: &[],
        columns: &[KO_MINUTES],
    },
    PageSpec {
        name: "zh-hans-notice",
        font: "noto-sans-sc",
        title_font: "noto-sans-sc",
        body_pt: 11.0,
        header: &[],
        columns: &[ZH_HANS],
    },
    PageSpec {
        name: "zh-hant-terms",
        font: "noto-sans-tc",
        title_font: "noto-sans-tc",
        body_pt: 11.0,
        header: &[],
        columns: &[ZH_HANT],
    },
    PageSpec {
        name: "ja-notice",
        font: "shippori-mincho",
        title_font: "shippori-mincho",
        body_pt: 11.0,
        header: &[],
        columns: &[JA_NOTICE],
    },
    PageSpec {
        name: "en-report",
        font: "crimson-text",
        title_font: "pt-sans",
        body_pt: 12.0,
        header: &[],
        columns: &[EN_REPORT],
    },
    PageSpec {
        name: "ko-report",
        font: "gowun-batang",
        title_font: "nanum-gothic",
        body_pt: 11.0,
        header: KO_REPORT_HEADER,
        columns: &[KO_REPORT_FIRST, KO_REPORT_SECOND, KO_REPORT_THIRD],
    },
    PageSpec {
        name: "zh-hans-forum",
        font: "noto-sans-sc",
        title_font: "noto-sans-sc",
        body_pt: 10.5,
        header: &[],
        columns: &[ZH_HANS_FORUM_LEFT, ZH_HANS_FORUM_RIGHT],
    },
    PageSpec {
        name: "ja-plan",
        font: "shippori-mincho",
        title_font: "shippori-mincho",
        body_pt: 11.0,
        header: &[],
        columns: &[JA_PLAN],
    },
    PageSpec {
        name: "en-dense",
        font: "crimson-text",
        title_font: "pt-sans",
        body_pt: 8.5,
        header: &[],
        columns: &[EN_DENSE],
    },
];

#[cfg(test)]
#[path = "page_specs.test.rs"]
mod tests;
