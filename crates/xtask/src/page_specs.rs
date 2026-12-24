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

const KO_LETTER: &[Block] = &[
    Block::Title("방과후학교 운영 계획 제출 안내"),
    Block::Table(Table {
        ruled: true,
        widths: &[2, 7],
        rows: &[
            &["문서번호", "교육지원과-1482"],
            &["시행일자", "2026. 5. 14."],
            &["수신", "관내 초등학교장"],
            &["참조", "교무부장, 방과후학교 담당 교사"],
            &["제목", "2026학년도 2학기 방과후학교 운영 계획 제출 안내"],
        ],
    }),
    Block::Paragraph("1. 관련: 교육지원과-1207(2026. 4. 22.) 방과후학교 운영 지침 개정 알림."),
    Block::Paragraph(
        "2. 위 관련 문서에 따라 2026학년도 2학기 방과후학교 운영 계획을 아래와 같이 받으니, 기한 안에 빠짐없이 제출하여 주시기 바랍니다.",
    ),
    Block::Paragraph("가. 제출 기한: 2026. 6. 19.(금) 18:00까지"),
    Block::Paragraph(
        "나. 제출 방법: 업무관리시스템의 '방과후학교' 게시판에 파일을 올리고, 공문으로는 보내지 않습니다.",
    ),
    Block::Paragraph(
        "다. 제출 내용: 개설 강좌 수(15개 이내), 강좌별 수강 인원, 강사 채용 계획, 수강료 및 재료비 산정 근거.",
    ),
    Block::Paragraph(
        "3. 강좌 수와 수강료는 학교운영위원회의 심의를 거쳐 정하되, 월 수강료가 30,000원을 넘는 강좌는 사유서를 함께 내야 합니다.",
    ),
    Block::Paragraph(
        "4. 돌봄교실과 시간이 겹치는 강좌는 학생 안전을 위하여 담당 교사 1명 이상이 상주하도록 편성하고, 그 방법을 계획서 5쪽에 적어 주시기 바랍니다.",
    ),
    Block::Paragraph(
        "5. 계획서의 서식은 첨부 파일을 쓰시고, 문의는 교육지원과 방과후학교 담당(전화 055-210-4417)에게 하여 주시기 바랍니다.",
    ),
    Block::Paragraph("붙임: 1. 계획서 서식 1부.  2. 작성 예시 1부.  끝."),
    Block::Title("남해교육지원청 교육장"),
];

const KO_TERMS: &[Block] = &[
    Block::Title("모바일 앱 성능 개선 결과 보고"),
    Block::Paragraph(
        "이번 개선은 3월 릴리스(v4.2)에서 확인된 느린 시작 시간을 줄이는 데 초점을 두었습니다. 안드로이드와 iOS 모두 콜드 스타트가 평균 3.4초였고, 목표는 2초 이내였습니다. 원인을 찾기 위해 프로파일러로 시작 경로를 살펴본 결과, 초기화 단계에서 불필요한 네트워크 호출 7건이 동기식으로 실행되고 있었습니다.",
    ),
    Block::Paragraph(
        "첫째, 설정 값을 내려받는 API 호출을 백그라운드 스레드로 옮기고 캐시를 적용했습니다. 둘째, 이미지 라이브러리를 지연 로딩(lazy loading) 방식으로 바꾸어 메모리 사용량을 38MB에서 24MB로 낮추었습니다. 셋째, 로그 수집기를 SDK 최신 버전으로 올려 초기화 비용을 줄였습니다.",
    ),
    Block::Table(Table {
        ruled: false,
        widths: &[3, 2, 2, 2],
        rows: &[
            &["지표", "개선 전", "개선 후", "변화"],
            &["콜드 스타트(초)", "3.4", "1.7", "-50%"],
            &["메모리(MB)", "38", "24", "-37%"],
            &["충돌률(%)", "0.62", "0.31", "-0.31p"],
            &["앱 크기(MB)", "71.5", "68.9", "-3.6%"],
        ],
    }),
    Block::Paragraph(
        "측정은 중급 사양 기기 12대에서 각 30회씩 반복했고, 값은 중앙값입니다. 오차는 최대 ±0.2초였습니다. 사용자 리뷰 평점은 릴리스 직후 4.1에서 4.4로 올랐으며, '느리다'는 언급은 월 210건에서 64건으로 줄었습니다.",
    ),
    Block::Title("남은 과제"),
    Block::Paragraph(
        "오래된 기기(RAM 2GB 이하)에서는 여전히 2.6초가 걸립니다. 다음 스프린트에서는 스플래시 화면 구간을 별도로 측정하고, 렌더링 파이프라인의 첫 프레임 시간을 60ms 이하로 맞추는 작업을 진행합니다. 또한 CI에서 성능 회귀를 자동으로 잡도록 기준선(baseline)을 저장하겠습니다.",
    ),
    Block::Paragraph(
        "세부 수치와 측정 스크립트는 팀 위키의 '성능' 항목에 올려 두었습니다. 질문은 #mobile-perf 채널로 남겨 주세요.",
    ),
];

const ZH_HANT_NOTICE: &[Block] = &[
    Block::Title("社區大樓公共設施維護公告"),
    Block::Paragraph(
        "各位住戶您好：為確保大樓公共設施的安全與品質，管理委員會已與廠商議定，將於下列期間進行電梯保養及水塔清洗，施工期間造成不便，敬請見諒。",
    ),
    Block::List(List {
        marker: "◎",
        items: &[
            "電梯保養：二〇二六年六月八日至六月十二日，每日上午九時至十二時，A棟與B棟輪流停駛。",
            "水塔清洗：六月十五日（星期一）上午八時至下午四時，期間全棟停水，請於前一晚先行儲水。",
            "地下室消防檢測：六月十七日，檢測人員將逐層確認偵煙器與灑水頭，車輛請依現場指示暫停他處。",
        ],
    }),
    Block::Paragraph(
        "電梯停駛期間，行動不便的住戶如有需要，可向管理室申請專人協助，電話為（〇二）二五五五－三八二一，服務時間為每日上午七時至晚上十時。",
    ),
    Block::Paragraph(
        "另外，本次保養將更換三部電梯的鋼索與門機零件，費用共新臺幣十八萬六千元，已由公共基金支應，不須另外收費。住戶如發現電梯有異常聲響，請立即通報，切勿自行處理。",
    ),
    Block::Paragraph(
        "停水當日，管理室將在中庭設置臨時取水站，並備有桶裝飲用水，每戶限領兩桶。請住戶攜帶證件，並注意取水動線，避免擁擠。若有長者或幼兒需要照顧，請提早告知。",
    ),
    Block::Paragraph("社區管理委員會　謹啟　二〇二六年六月一日"),
];

const JA_SCHEDULE: &[Block] = &[
    Block::Title("夏季講習会のスケジュール"),
    Block::Paragraph(
        "今年の夏季講習会は、七月二十日から八月二日までの二週間、第二校舎で開催します。申し込みは六月三十日までです。時間割と費用は次の表のとおりです。",
    ),
    Block::Table(Table {
        ruled: true,
        widths: &[2, 3, 3, 3],
        rows: &[
            &[
                "日付",
                "午前（9:00〜12:00）",
                "午後（13:30〜16:30）",
                "担当",
            ],
            &["7月20日（月）", "数学の基礎", "英語の読解", "山本先生"],
            &["7月21日（火）", "国語の記述", "理科の実験", "中村先生"],
            &["7月22日（水）", "英語の文法", "社会の資料読み", "小林先生"],
            &["7月23日（木）", "数学の応用", "自習と質問", "山本先生"],
            &["7月24日（金）", "理科の観察", "確認テスト", "田中先生"],
        ],
    }),
    Block::Paragraph(
        "二週目の時間割は、第一週の確認テストの結果を見てから決め、七月二十七日に配布します。",
    ),
    Block::Table(Table {
        ruled: false,
        widths: &[3, 2, 2, 3],
        rows: &[
            &["コース", "回数", "受講料", "定員"],
            &["基礎コース", "10回", "18,000円", "30名"],
            &["標準コース", "10回", "22,500円", "24名"],
            &["発展コース", "10回", "27,000円", "20名"],
            &["個別相談", "2回", "6,000円", "8名"],
        ],
    }),
    Block::Paragraph(
        "兄弟姉妹で受講される場合は、二人目から受講料が一割引きになります。キャンセルは七月十日までに事務室へご連絡ください。お問い合わせは、電話〇三―五五五五―〇一七二（平日10時〜17時）で承ります。",
    ),
];

const EN_MEMO_HEADER: &[Block] = &[
    Block::Title("Memo: Warehouse Move, Phase 2"),
    Block::Table(Table {
        ruled: false,
        widths: &[1, 6],
        rows: &[
            &["To:", "Site leads, Inventory, Dispatch"],
            &["From:", "R. Alvarez, Facilities (ext. 4410)"],
            &["Date:", "Tuesday, 9 June 2026"],
            &["Re:", "Moving racks B7-B19 on 22-24 June"],
        ],
    }),
];

const EN_MEMO_LEFT: &[Block] = &[
    Block::Paragraph(
        "As agreed on 2 June, phase 2 of the move starts on Monday 22 June at 6:30 a.m. and should end by 5:00 p.m. on Wednesday 24 June. About 1,240 pallet positions will change location, which is roughly 38% of the remaining stock.",
    ),
    Block::Paragraph(
        "Dispatch will keep two loading bays (3 and 4) open from 7:00 to 15:00 each day. Bay 5 closes on the 22nd; trucks booked there (14 in total) must be re-routed by Friday 12 June. Please send the new slots to dispatch@northfield.example, not to the shared inbox.",
    ),
    Block::Paragraph(
        "Inventory: cycle counts for racks B7-B19 are due before the move, i.e. by 19 June. Any pallet with a mismatch greater than 2 units must be recounted and signed off by a second person (initials plus time). Labels printed after 17 June carry the new codes, for example C-04-117 instead of B-12-044.",
    ),
    Block::Paragraph(
        "Safety: forklift traffic will be one-way (north to south) in aisles 6-9. Hi-vis vests and safety shoes are required; visitors must check in at the gate house and wait for an escort.",
    ),
];

const EN_MEMO_RIGHT: &[Block] = &[
    Block::Paragraph(
        "Staffing: 18 agency workers start on the 22nd and are covered by the site induction at 6:00 a.m. Team leaders, please nominate one buddy per five workers by Monday 15 June. Overtime above 10 hours a week needs approval from Facilities (budget: $4,850).",
    ),
    Block::Paragraph(
        "What stays the same: inbound receiving, returns, and the cold room are not affected. Orders placed before 2:00 p.m. still ship the same day, although pick times may rise by 10-15 minutes while the aisles are shared with the move crews.",
    ),
    Block::Paragraph(
        "Questions? Call me on ext. 4410 or ask at the Thursday stand-up (8:15, canteen). A floor plan with the new numbering (version 3, dated 8 June) is pinned in the staff room and on the intranet under \"Facilities / Move\".",
    ),
    Block::Paragraph(
        "Thank you all for the effort so far: phase 1 finished one day early and without a single lost-time injury. Let's repeat that.",
    ),
];

const KO_INVOICE: &[Block] = &[
    Block::Title("거래명세서 Invoice No. 2026-0587"),
    Block::Paragraph(
        "공급자: 한빛시스템(주)  사업자등록번호 214-86-30915  대표 오세훈  Tel 02-3412-7788",
    ),
    Block::Paragraph(
        "공급받는 자: 동진에너지 구매팀 박소연 과장님  발행일 2026. 3. 27.  결제 조건 월말 마감, 익월 10일 입금",
    ),
    Block::Table(Table {
        ruled: false,
        widths: &[1, 5, 1, 2, 2],
        rows: &[
            &["No.", "품목 (Description)", "수량", "단가(원)", "금액(원)"],
            &[
                "1",
                "서버 모니터링 라이선스 (annual)",
                "3",
                "480,000",
                "1,440,000",
            ],
            &["2", "백업 스토리지 2TB", "2", "315,000", "630,000"],
            &["3", "네트워크 스위치 24-port", "1", "268,500", "268,500"],
            &[
                "4",
                "현장 설치 및 점검 (on-site)",
                "1",
                "350,000",
                "350,000",
            ],
            &["5", "케이블 및 소모품 set", "4", "12,750", "51,000"],
        ],
    }),
    Block::Paragraph(
        "공급가액 2,739,500원, 부가세(VAT 10%) 273,950원, 합계 3,013,450원입니다. 입금 계좌는 우리은행 1005-402-318276, 예금주 한빛시스템(주)입니다.",
    ),
    Block::Paragraph(
        "비고: 라이선스 키는 입금 확인 후 이메일(license@hanbit.example)로 보내 드리며, 설치 일정은 4월 6일(월) 오전 10시로 협의되었습니다. 문의 사항은 담당자 김도현 대리(내선 214)에게 연락해 주세요. 감사합니다.",
    ),
];

const JA_TIMETABLE: &[Block] = &[
    Block::Title("市民講座の開講日程"),
    Block::Paragraph(
        "公民館では、秋の市民講座を十月から十二月まで開きます。各講座は定員に達し次第、受け付けを終了します。会場の変更があった場合は、掲示板と窓口でお知らせします。",
    ),
    Block::Table(Table {
        ruled: true,
        widths: &[3, 3, 3, 3, 3],
        rows: &[
            &["曜日", "第一講座", "第二講座", "会場", "定員"],
            &["月曜日", "水彩画入門", "俳句を楽しむ", "二階和室", "十五名"],
            &["火曜日", "健康体操", "古文書の読み方", "大広間", "二十名"],
            &["水曜日", "パソコン基礎", "写真の撮り方", "情報室", "十二名"],
            &["木曜日", "郷土の歴史", "園芸の知識", "第一会議室", "三十名"],
            &["金曜日", "合唱の会", "手編みの小物", "音楽室", "二十五名"],
        ],
    }),
    Block::Paragraph(
        "受講を希望する方は、窓口にある申込用紙に氏名と連絡先を書いて提出してください。電話での申し込みは、平日の午前九時から午後五時まで受け付けます。",
    ),
    Block::Table(Table {
        ruled: false,
        widths: &[4, 3, 3],
        rows: &[
            &["区分", "受講料", "教材費"],
            &["市内在住の方", "二千四百円", "六百円"],
            &["市外在住の方", "三千六百円", "六百円"],
            &["六十五歳以上の方", "千二百円", "三百円"],
        ],
    }),
    Block::Paragraph(
        "雨や雪で交通機関が止まった場合は、その日の講座を中止します。中止の連絡は、午前七時までにホームページへ掲載します。",
    ),
];

const JA_GUIDE: &[Block] = &[
    Block::Title("市民図書館のご利用案内"),
    Block::Paragraph(
        "市民図書館は、どなたでも無料でご利用いただけます。はじめて本を借りる方は、一階のカウンターで利用者カードをお作りください。住所と氏名を確認できる書類があれば、その場で発行いたします。",
    ),
    Block::Heading("貸出と返却"),
    Block::Paragraph(
        "本と雑誌は一人十冊まで、二週間借りることができます。次に予約している方がいなければ、一度だけ期間を延ばせます。延長の手続きは、カウンターのほか、電話やホームページからも受け付けています。",
    ),
    Block::Paragraph(
        "返却は、開館中はカウンターへ、閉館後は正面玄関の横にある返却ポストへお願いします。ただし、音楽や映像の資料は壊れやすいため、必ずカウンターまでお持ちください。",
    ),
    Block::Heading("館内でのお願い"),
    Block::List(List {
        marker: "●",
        items: &[
            "閲覧室では、携帯電話の通話をご遠慮ください。",
            "飲み物は、ふたの付いた容器に入ったものだけ持ち込めます。",
            "資料の写しを取りたいときは、申込書に記入して係員にお渡しください。",
            "忘れ物は三か月のあいだ事務室で預かり、その後は処分します。",
        ],
    }),
    Block::Heading("調べもののご相談"),
    Block::Paragraph(
        "探している本が見つからないときや、地域の歴史を調べたいときは、二階の相談窓口へお越しください。ほかの図書館から取り寄せることもでき、届くまでに一週間ほどかかります。届きましたら、メールまたは電話でお知らせします。",
    ),
    Block::Paragraph(
        "開館時間は午前九時三十分から午後七時までです。毎週月曜日と月末の整理日は休館します。ご意見やご要望がありましたら、館内の投書箱をご利用ください。",
    ),
];

const JA_NOVEL_HEADER: &[Block] = &[Block::Title("坊っちゃん")];

const JA_NOVEL_LEFT: &[Block] = &[
    Block::Paragraph(
        "親譲りの無鉄砲で小供の時から損ばかりしている。小学校に居る時分学校の二階から飛び降りて一週間ほど腰を抜かした事がある。なぜそんな無闇をしたと聞く人があるかも知れぬ。別段深い理由でもない。新築の二階から首を出していたら、同級生の一人が冗談に、いくら威張っても、そこから飛び降りる事は出来まい。弱虫やーい。と囃したからである。小使に負ぶさって帰って来た時、おやじが大きな眼をして二階ぐらいから飛び降りて腰を抜かす奴があるかと云ったから、この次は抜かさずに飛んで見せますと答えた。",
    ),
    Block::Paragraph(
        "親類のものから西洋製のナイフを貰って奇麗な刃を日に翳して、友達に見せていたら、一人が光る事は光るが切れそうもないと云った。切れぬ事があるか、何でも切ってみせると受け合った。そんなら君の指を切ってみろと注文したから、何だ指ぐらいこの通りだと右の手の親指の甲をはすに切り込んだ。幸ナイフが小さいのと、親指の骨が堅かったので、今だに親指は手に付いている。しかし創痕は死ぬまで消えぬ。",
    ),
];

const JA_NOVEL_RIGHT: &[Block] = &[Block::Paragraph(
    "庭を東へ二十歩に行き尽すと、南上がりにいささかばかりの菜園があって、真中に栗の木が一本立っている。これは命より大事な栗だ。実の熟する時分は起き抜けに背戸を出て落ちた奴を拾ってきて、学校で食う。菜園の西側が山城屋という質屋の庭続きで、この質屋に勘太郎という十三四の倅が居た。勘太郎は無論弱虫である。弱虫の癖に四つ目垣を乗りこえて、栗を盗みにくる。ある日の夕方折戸の蔭に隠れて、とうとう勘太郎を捕まえてやった。その時勘太郎は逃げ路を失って、一生懸命に飛びかかってきた。向うは二つばかり年上である。弱虫だが力は強い。鉢の開いた頭を、こっちの胸へ宛ててぐいぐい押した拍子に、勘太郎の頭がすべって、おれの袷の袖の中にはいった。邪魔になって手が使えぬから、無暗に手を振ったら、袖の中にある勘太郎の頭が、右左へぐらぐら靡いた。しまいに苦しがって袖の中から、おれの二の腕へ食い付いた。痛かったから勘太郎を垣根へ押しつけておいて、足搦をかけて向うへ倒してやった。山城屋の地面は菜園より六尺がた低い。勘太郎は四つ目垣を半分崩して、自分の領分へ真逆様に落ちて、ぐうと云った。勘太郎が落ちるときに、おれの袷の片袖がもげて、急に手が自由になった。その晩母が山城屋に詫びに行ったついでに袷の片袖も取り返して来た。",
)];

const ZH_HANT_GUIDE: &[Block] = &[
    Block::Title("新進同仁電腦使用須知"),
    Block::Paragraph(
        "歡迎加入本公司。為了讓大家盡快熟悉工作環境，資訊部整理了下列說明，請在報到後一週內完成設定，並妥善保管自己的帳號與密碼。",
    ),
    Block::Heading("帳號與密碼"),
    Block::Paragraph(
        "每位同仁的帳號由人事部於報到當天發放，初次登入時系統會要求更換密碼。新密碼至少需要十二個字元，並且同時包含大寫字母、小寫字母與數字。請勿把密碼寫在便條紙上，也不要與他人共用。",
    ),
    Block::Paragraph(
        "如果忘記密碼，可以撥打服務專線，或親自到三樓資訊室辦理。處理人員會先核對身分證件，確認無誤後才會重新設定，整個過程大約需要十分鐘。",
    ),
    Block::Heading("檔案與備份"),
    Block::Paragraph(
        "工作上的文件請儲存在公司提供的雲端硬碟，不要只放在個人電腦的桌面。系統每天凌晨兩點自動備份一次，保存期限為九十天，超過期限的舊版本將被刪除。",
    ),
    Block::Paragraph(
        "攜帶外接儲存裝置進入辦公室之前，必須先經過資訊部檢查。涉及客戶資料的檔案，禁止複製到私人手機或寄到個人信箱，違反規定者將依內部辦法處理。",
    ),
    Block::Heading("遇到問題時"),
    Block::Paragraph(
        "網路中斷、印表機故障或軟體無法開啟時，請先重新啟動裝置，再到內部網站填寫報修單。緊急狀況可於上班時間撥打分機八五〇，我們會在一個小時內回覆。",
    ),
];

const KO_EN_FORM: &[Block] = &[
    Block::Title("방문자 등록 신청서 (Visitor Registration)"),
    Block::Paragraph(
        "본관 출입을 원하시는 분은 아래 항목을 적어 안내 데스크에 제출해 주십시오. Please fill in every field in block letters.",
    ),
    Block::Table(Table {
        ruled: true,
        widths: &[3, 6],
        rows: &[
            &["성명 (Full name)", "Daniel Hyun-woo Park"],
            &["소속 (Company)", "Larkspur Logistics Co., Ltd."],
            &["방문 대상 (Host)", "품질보증팀 정하은 책임"],
            &["방문 목적 (Purpose)", "Annual supplier audit"],
            &["방문 일시 (Date)", "2026. 11. 5.(Thu) 14:00 - 16:30"],
            &["차량 번호 (Plate)", "37가 4821"],
            &["연락처 (Phone)", "010-5530-2194"],
        ],
    }),
    Block::Paragraph(
        "주의 사항 (Notes): 방문증은 건물 안에서 항상 보이게 달아야 하며, 퇴실할 때 반드시 반납합니다. Cameras and recording devices are not allowed in the laboratory without written approval.",
    ),
    Block::Paragraph(
        "개인정보는 출입 관리 목적으로만 쓰이고 30일 뒤에 파기됩니다. Your data is kept for 30 days and then deleted.",
    ),
    Block::Table(Table {
        ruled: false,
        widths: &[2, 3, 2, 3],
        rows: &[
            &["확인자", "Reception: 윤서아", "승인", "Host: 정하은"],
            &["입실", "14:05", "퇴실", "16:20"],
        ],
    }),
];

const EN_TWO_COLUMNS_HEADER: &[Block] = &[Block::Title("Harbour Festival: Visitor Guide")];

const EN_TWO_COLUMNS_LEFT: &[Block] = &[
    Block::Heading("Getting there"),
    Block::Paragraph(
        "The festival fills the old fish market and the quays on both sides of the inner basin. Trains stop at Quay Street every ten minutes, and the walk from the platform takes about six minutes along a flat, well-lit path. Cars are not allowed near the water, so please use the park-and-ride lot on Mill Lane.",
    ),
    Block::Paragraph(
        "Cyclists can leave their bikes at the staffed stands by the lock gates. Each stand is watched until midnight, and a ticket is handed out for every bike. Lost tickets cost five pounds to replace.",
    ),
    Block::Heading("Food and drink"),
    Block::Paragraph(
        "More than forty stalls sell local cheese, smoked fish, flatbreads, and cider. Most take cards, but a few of the smaller stalls on the east quay only accept cash, and the nearest cash machine is outside the library. Water refill points are marked with blue flags.",
    ),
];

const EN_TWO_COLUMNS_RIGHT: &[Block] = &[
    Block::Heading("Music and boats"),
    Block::Paragraph(
        "Live music runs from noon until ten each evening on three stages. The folk stage is under the covered market, the brass bands play on the lock bridge, and the late sets take place on a floating barge. Seats are limited, so arrive early for anything that starts after dusk.",
    ),
    Block::Paragraph(
        "Rowing races begin at two o'clock on Saturday and Sunday. Visitors may watch from the steps of the harbour office, which gives the best view of the finish, or from the grass bank near the old crane.",
    ),
    Block::Heading("Looking after each other"),
    Block::Paragraph(
        "A first aid post stands beside the clock tower and is staffed all day. If a child gets separated from the family, bring them to any steward in a yellow jacket. Lost property is kept at the information tent until Monday, and afterwards at the town hall.",
    ),
];

const EN_FINE_PRINT: &[Block] = &[
    Block::Title("Terms of Hire"),
    Block::Paragraph(
        "1. Definitions. In these terms, the Owner means the company that lets the equipment, the Hirer means the person or firm named on the order form, and the Equipment means every item listed on that form together with its cases, leads, and fittings. A day means any period of twenty-four hours that begins when the Equipment leaves the depot.",
    ),
    Block::Paragraph(
        "2. Payment. The hire charge is due in full seven days before collection unless a credit account has been agreed in writing. A deposit of one quarter of the replacement value is taken at collection and returned within ten working days of the safe return of the Equipment, less any sums owed under clause 5.",
    ),
    Block::Paragraph(
        "3. Care of the Equipment. The Hirer shall keep the Equipment dry, clean, and secure, and shall not lend it to another person or take it abroad without the consent of the Owner. Any fault must be reported by telephone on the day it appears. The Hirer shall not open, repair, or alter any item, and shall not remove any label or serial number.",
    ),
    Block::Paragraph(
        "4. Delivery and return. Equipment collected from the depot must be returned there by half past nine on the morning after the final day of hire. Late return is charged at one and a half times the daily rate for each day or part of a day. Where the Owner delivers the Equipment, the charge for carriage is shown on the order form and is not refundable.",
    ),
    Block::Paragraph(
        "5. Loss and damage. The Hirer is responsible for loss or damage from the moment of collection until the Equipment is checked in by the Owner, whatever the cause, and shall pay the cost of repair or, if repair is not possible, the replacement value shown on the order form. Normal wear is not charged. Cleaning is charged at fifteen pounds an hour where an item comes back in an unfit state.",
    ),
    Block::Paragraph(
        "6. Insurance. The Owner does not insure the Equipment for the Hirer. A Hirer who wishes to be covered should arrange cover that names the Equipment and takes effect at collection. Proof of cover must be shown on request, and the Owner may refuse to let the Equipment if it is not shown.",
    ),
    Block::Paragraph(
        "7. Liability. The Owner is not liable for any loss of profit, booking, or data that follows from a fault in the Equipment, and in every case the liability of the Owner is limited to the hire charge paid for the item concerned. Nothing in these terms limits liability for death or personal injury caused by negligence.",
    ),
    Block::Paragraph(
        "8. Ending the hire. The Owner may end the hire at once and collect the Equipment, entering the premises where it is kept, if the Hirer breaks these terms, falls behind with a payment, or becomes insolvent. No refund is due for the time that remains. These terms are governed by the law of England and Wales.",
    ),
];

const ZH_HANS_ROSTER: &[Block] = &[
    Block::Title("校园运动会参赛名单"),
    Block::Paragraph(
        "本次运动会定于十月二十四日在学校操场举行，现将各年级报名的项目和领队教师公布如下，请同学们核对自己的姓名和项目，如有错误，请在本周五之前告知班主任。",
    ),
    Block::Table(Table {
        ruled: true,
        widths: &[2, 3, 3, 2, 2],
        rows: &[
            &["年级", "项目", "参赛人数", "领队", "场地"],
            &["初一", "跳远、跳绳", "二十四人", "王老师", "沙坑"],
            &["初二", "接力、铅球", "三十一人", "李老师", "跑道"],
            &["初三", "长跑、跳高", "二十八人", "赵老师", "看台"],
            &["高一", "篮球、拔河", "三十六人", "陈老师", "球场"],
            &["高二", "排球、短跑", "三十三人", "刘老师", "球场"],
        ],
    }),
    Block::Paragraph(
        "比赛当天，请所有参赛同学在早上七点半到操场集合，穿运动鞋，并自带水杯。医务室会在看台旁设立临时服务点，为身体不适的同学提供帮助。",
    ),
    Block::Paragraph(
        "各班的啦啦队将在中午十二点进行展示，评委由体育组和学生会共同担任。获奖班级将得到奖状，并在下周一的升旗仪式上受到表扬。",
    ),
    Block::Table(Table {
        ruled: false,
        widths: &[3, 3, 4],
        rows: &[
            &["时间", "内容", "地点"],
            &["七点半", "集合点名", "操场中央"],
            &["八点半", "开幕式", "主席台前"],
            &["十点整", "田赛开始", "沙坑和跑道"],
            &["下午三点", "颁奖典礼", "主席台前"],
        ],
    }),
];

const KO_OFFICIAL: &[Block] = &[
    Block::Title("시\u{00B7}군\u{00B7}구 공공도서관 운영 지침 개정 안내"),
    Block::Paragraph("1. 관련: 문화체육과-2231(2026. 3. 9.) 공공도서관 운영 실태 점검 결과 알림."),
    Block::Paragraph(
        "2. 위 점검 결과에 따라 시\u{318D}군\u{318D}구 공공도서관과 읍\u{318D}면\u{318D}동 작은도서관의 운영 지침을 아래와 같이 고치니, 각 기관은 소속 직원과 이용자에게 널리 알려 주시기 바랍니다.",
    ),
    Block::Paragraph(
        "가. 대상 기관: 시\u{00B7}군\u{00B7}구립 도서관 41곳, 읍\u{00B7}면\u{00B7}동 작은도서관 126곳, 학교\u{00B7}기업 부설 문고 가운데 협약을 맺은 곳.",
    ),
    Block::Paragraph(
        "나. 주요 내용: 개관 시간, 대출\u{00B7}반납 절차, 자료 구입\u{00B7}폐기 기준, 열람실 좌석 배정 방식.",
    ),
    Block::Paragraph(
        "다. 시행 시기: 2026. 7. 1.부터 시행하되, 준비가 덜 된 기관은 9. 30.까지 미룰 수 있습니다.",
    ),
    Block::Paragraph(
        "3. 개관 시간은 평일 09:00 ~ 21:00, 토\u{00B7}일요일 09:00 ~ 18:00으로 하고, 설\u{00B7}추석 연휴와 기관장이 정한 날에는 쉽니다. 이용자가 하루 평균 50명 ≤ 인원 < 200명인 곳은 야간 개관을 주 3일로 줄일 수 있습니다.",
    ),
    Block::Paragraph(
        "4. 대출 절차는 회원 확인 → 자료 확인 → 대출 처리 → 반납 예정일 안내 순서로 하며, 다음 보기 가운데 하나에 해당하면 대출을 제한합니다.",
    ),
    Block::Paragraph("ㄱ. 연체 자료가 3권 이상이거나 연체 일수가 30일을 넘은 경우"),
    Block::Paragraph("ㄴ. 훼손\u{00B7}분실한 자료를 변상하지 않은 경우"),
    Block::Paragraph("ㄷ. 다른 사람의 회원증을 빌려 쓴 경우"),
    Block::Paragraph(
        "5. 위 ㄱ, ㄴ에 해당하는 이용자는 사유가 없어진 날부터, ㄷ에 해당하는 이용자는 1개월 뒤부터 다시 대출할 수 있습니다. 궁금한 점은 문화체육과 도서관지원팀(내선 3127)으로 물어 주십시오.",
    ),
    Block::Paragraph("붙임 1. 개정 운영 지침 1부. 2. 신\u{00B7}구 조문 대비표 1부. 끝."),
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
    PageSpec {
        name: "ko-letter",
        font: "nanum-myeongjo",
        title_font: "nanum-gothic",
        body_pt: 11.0,
        header: &[],
        columns: &[KO_LETTER],
    },
    PageSpec {
        name: "ko-official",
        font: "nanum-gothic",
        title_font: "nanum-gothic",
        body_pt: 11.0,
        header: &[],
        columns: &[KO_OFFICIAL],
    },
    PageSpec {
        name: "ko-terms",
        font: "nanum-gothic",
        title_font: "nanum-gothic",
        body_pt: 10.0,
        header: &[],
        columns: &[KO_TERMS],
    },
    PageSpec {
        name: "zh-hant-notice",
        font: "noto-sans-tc",
        title_font: "noto-sans-tc",
        body_pt: 11.0,
        header: &[],
        columns: &[ZH_HANT_NOTICE],
    },
    PageSpec {
        name: "ja-schedule",
        font: "shippori-mincho",
        title_font: "shippori-mincho",
        body_pt: 10.5,
        header: &[],
        columns: &[JA_SCHEDULE],
    },
    PageSpec {
        name: "en-memo",
        font: "crimson-text",
        title_font: "pt-sans",
        body_pt: 9.0,
        header: EN_MEMO_HEADER,
        columns: &[EN_MEMO_LEFT, EN_MEMO_RIGHT],
    },
    PageSpec {
        name: "ko-invoice",
        font: "nanum-gothic",
        title_font: "nanum-gothic",
        body_pt: 10.0,
        header: &[],
        columns: &[KO_INVOICE],
    },
    PageSpec {
        name: "ja-timetable",
        font: "shippori-mincho",
        title_font: "shippori-mincho",
        body_pt: 10.0,
        header: &[],
        columns: &[JA_TIMETABLE],
    },
    PageSpec {
        name: "zh-hant-guide",
        font: "noto-sans-tc",
        title_font: "noto-sans-tc",
        body_pt: 10.5,
        header: &[],
        columns: &[ZH_HANT_GUIDE],
    },
    PageSpec {
        name: "ko-en-form",
        font: "nanum-gothic",
        title_font: "nanum-gothic",
        body_pt: 10.0,
        header: &[],
        columns: &[KO_EN_FORM],
    },
    PageSpec {
        name: "en-two-columns",
        font: "pt-sans",
        title_font: "pt-sans",
        body_pt: 10.0,
        header: EN_TWO_COLUMNS_HEADER,
        columns: &[EN_TWO_COLUMNS_LEFT, EN_TWO_COLUMNS_RIGHT],
    },
    PageSpec {
        name: "en-fine-print",
        font: "crimson-text",
        title_font: "pt-sans",
        body_pt: 7.5,
        header: &[],
        columns: &[EN_FINE_PRINT],
    },
    PageSpec {
        name: "zh-hans-roster",
        font: "noto-sans-sc",
        title_font: "noto-sans-sc",
        body_pt: 10.0,
        header: &[],
        columns: &[ZH_HANS_ROSTER],
    },
    PageSpec {
        name: "ja-guide",
        font: "shippori-mincho",
        title_font: "shippori-mincho",
        body_pt: 10.5,
        header: &[],
        columns: &[JA_GUIDE],
    },
    PageSpec {
        name: "ja-novel",
        font: "ibm-plex-sans-jp",
        title_font: "ibm-plex-sans-jp",
        body_pt: 10.0,
        header: JA_NOVEL_HEADER,
        columns: &[JA_NOVEL_LEFT, JA_NOVEL_RIGHT],
    },
];

#[cfg(test)]
#[path = "page_specs.test.rs"]
mod tests;
