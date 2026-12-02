window.ROUTES_DB = {
  // =========================================================================
  // ЯПОНИЯ — внутренние рейсы ANA / JAL / Skymark / StarFlyer
  // =========================================================================
  "nh251-hnd-fuk": { "flight": "ANA251", "airline": "ANA", "aircraft": "B738", "origin": { "icao": "RJTT", "city": "Tokyo" }, "destination": { "icao": "RJFF", "city": "Fukuoka" }, "eet": "01:35" },
  "nh252-fuk-hnd": { "flight": "ANA252", "airline": "ANA", "aircraft": "B738", "origin": { "icao": "RJFF", "city": "Fukuoka" }, "destination": { "icao": "RJTT", "city": "Tokyo" }, "eet": "01:35" },
  "nh051-hnd-cts": { "flight": "ANA051", "airline": "ANA", "aircraft": "B738", "origin": { "icao": "RJTT", "city": "Tokyo" }, "destination": { "icao": "RJCC", "city": "Sapporo" }, "eet": "01:30" },
  "nh052-cts-hnd": { "flight": "ANA052", "airline": "ANA", "aircraft": "B738", "origin": { "icao": "RJCC", "city": "Sapporo" }, "destination": { "icao": "RJTT", "city": "Tokyo" }, "eet": "01:40" },
  "nh471-hnd-oka": { "flight": "ANA471", "airline": "ANA", "aircraft": "B738", "origin": { "icao": "RJTT", "city": "Tokyo" }, "destination": { "icao": "ROAH", "city": "Okinawa" }, "eet": "02:30" },
  "nh472-oka-hnd": { "flight": "ANA472", "airline": "ANA", "aircraft": "B738", "origin": { "icao": "ROAH", "city": "Okinawa" }, "destination": { "icao": "RJTT", "city": "Tokyo" }, "eet": "02:20" },
  "jl301-hnd-fuk": { "flight": "JAL301", "airline": "JAL", "aircraft": "B738", "origin": { "icao": "RJTT", "city": "Tokyo" }, "destination": { "icao": "RJFF", "city": "Fukuoka" }, "eet": "01:35" },
  "jl302-fuk-hnd": { "flight": "JAL302", "airline": "JAL", "aircraft": "B738", "origin": { "icao": "RJFF", "city": "Fukuoka" }, "destination": { "icao": "RJTT", "city": "Tokyo" }, "eet": "01:35" },
  "jl501-hnd-cts": { "flight": "JAL501", "airline": "JAL", "aircraft": "B738", "origin": { "icao": "RJTT", "city": "Tokyo" }, "destination": { "icao": "RJCC", "city": "Sapporo" }, "eet": "01:30" },
  "jl502-cts-hnd": { "flight": "JAL502", "airline": "JAL", "aircraft": "B738", "origin": { "icao": "RJCC", "city": "Sapporo" }, "destination": { "icao": "RJTT", "city": "Tokyo" }, "eet": "01:40" },
  "jl101-hnd-itm": { "flight": "JAL101", "airline": "JAL", "aircraft": "B738", "origin": { "icao": "RJTT", "city": "Tokyo" }, "destination": { "icao": "RJOO", "city": "Osaka" }, "eet": "01:05" },
  "jl102-itm-hnd": { "flight": "JAL102", "airline": "JAL", "aircraft": "B738", "origin": { "icao": "RJOO", "city": "Osaka" }, "destination": { "icao": "RJTT", "city": "Tokyo" }, "eet": "01:05" },
  "bc001-hnd-fuk": { "flight": "SKY001", "airline": "SKY", "aircraft": "B738", "origin": { "icao": "RJTT", "city": "Tokyo" }, "destination": { "icao": "RJFF", "city": "Fukuoka" }, "eet": "01:35" },
  "bc002-fuk-hnd": { "flight": "SKY002", "airline": "SKY", "aircraft": "B738", "origin": { "icao": "RJFF", "city": "Fukuoka" }, "destination": { "icao": "RJTT", "city": "Tokyo" }, "eet": "01:35" },
  "7g041-hnd-fuk": { "flight": "SFJ041", "airline": "SFJ", "aircraft": "A320", "origin": { "icao": "RJTT", "city": "Tokyo" }, "destination": { "icao": "RJFF", "city": "Fukuoka" }, "eet": "01:35" },
  "7g042-fuk-hnd": { "flight": "SFJ042", "airline": "SFJ", "aircraft": "A320", "origin": { "icao": "RJFF", "city": "Fukuoka" }, "destination": { "icao": "RJTT", "city": "Tokyo" }, "eet": "01:35" },

  // =========================================================================
  // РОССИЯ — внутренние рейсы Aeroflot / S7 / Pobeda / Ural
  // =========================================================================
  "su100-svo-led": { "flight": "AFL100", "airline": "AFL", "aircraft": "B738", "origin": { "icao": "UUEE", "city": "Moscow" }, "destination": { "icao": "ULLI", "city": "St. Petersburg" }, "eet": "01:20" },
  "su101-led-svo": { "flight": "AFL101", "airline": "AFL", "aircraft": "B738", "origin": { "icao": "ULLI", "city": "St. Petersburg" }, "destination": { "icao": "UUEE", "city": "Moscow" }, "eet": "01:25" },
  "su1122-svo-aer": { "flight": "AFL1122", "airline": "AFL", "aircraft": "B738", "origin": { "icao": "UUEE", "city": "Moscow" }, "destination": { "icao": "URSS", "city": "Sochi" }, "eet": "03:45" },
  "su1123-aer-svo": { "flight": "AFL1123", "airline": "AFL", "aircraft": "B738", "origin": { "icao": "URSS", "city": "Sochi" }, "destination": { "icao": "UUEE", "city": "Moscow" }, "eet": "03:50" },
  "su1400-svo-svx": { "flight": "AFL1400", "airline": "AFL", "aircraft": "A320", "origin": { "icao": "UUEE", "city": "Moscow" }, "destination": { "icao": "USSS", "city": "Yekaterinburg" }, "eet": "02:15" },
  "su1401-svx-svo": { "flight": "AFL1401", "airline": "AFL", "aircraft": "A320", "origin": { "icao": "USSS", "city": "Yekaterinburg" }, "destination": { "icao": "UUEE", "city": "Moscow" }, "eet": "02:20" },
  "su1830-svo-msq": { "flight": "AFL1830", "airline": "AFL", "aircraft": "A320", "origin": { "icao": "UUEE", "city": "Moscow" }, "destination": { "icao": "UMMS", "city": "Minsk" }, "eet": "01:20" },
  "su1831-msq-svo": { "flight": "AFL1831", "airline": "AFL", "aircraft": "A320", "origin": { "icao": "UMMS", "city": "Minsk" }, "destination": { "icao": "UUEE", "city": "Moscow" }, "eet": "01:25" },
  "s71001-dme-ovb": { "flight": "S7S1001", "airline": "S7S", "aircraft": "B738", "origin": { "icao": "UUDD", "city": "Moscow" }, "destination": { "icao": "UNNT", "city": "Novosibirsk" }, "eet": "04:00" },
  "s71002-ovb-dme": { "flight": "S7S1002", "airline": "S7S", "aircraft": "B738", "origin": { "icao": "UNNT", "city": "Novosibirsk" }, "destination": { "icao": "UUDD", "city": "Moscow" }, "eet": "04:05" },
  "s71141-dme-ikt": { "flight": "S7S1141", "airline": "S7S", "aircraft": "A320", "origin": { "icao": "UUDD", "city": "Moscow" }, "destination": { "icao": "UIII", "city": "Irkutsk" }, "eet": "05:30" },
  "s71142-ikt-dme": { "flight": "S7S1142", "airline": "S7S", "aircraft": "A320", "origin": { "icao": "UIII", "city": "Irkutsk" }, "destination": { "icao": "UUDD", "city": "Moscow" }, "eet": "05:45" },
  "s75221-ovb-vvo": { "flight": "S7S5221", "airline": "S7S", "aircraft": "B738", "origin": { "icao": "UNNT", "city": "Novosibirsk" }, "destination": { "icao": "UHWW", "city": "Vladivostok" }, "eet": "05:45" },
  "s75222-vvo-ovb": { "flight": "S7S5222", "airline": "S7S", "aircraft": "B738", "origin": { "icao": "UHWW", "city": "Vladivostok" }, "destination": { "icao": "UNNT", "city": "Novosibirsk" }, "eet": "05:45" },
  "dp100-svo-led": { "flight": "PBD100", "airline": "PBD", "aircraft": "B738", "origin": { "icao": "UUEE", "city": "Moscow" }, "destination": { "icao": "ULLI", "city": "St. Petersburg" }, "eet": "01:20" },
  "dp101-led-svo": { "flight": "PBD101", "airline": "PBD", "aircraft": "B738", "origin": { "icao": "ULLI", "city": "St. Petersburg" }, "destination": { "icao": "UUEE", "city": "Moscow" }, "eet": "01:25" },
  "u6261-dme-svx": { "flight": "SVR261", "airline": "SVR", "aircraft": "A320", "origin": { "icao": "UUDD", "city": "Moscow" }, "destination": { "icao": "USSS", "city": "Yekaterinburg" }, "eet": "02:15" },
  "u6262-svx-dme": { "flight": "SVR262", "airline": "SVR", "aircraft": "A320", "origin": { "icao": "USSS", "city": "Yekaterinburg" }, "destination": { "icao": "UUDD", "city": "Moscow" }, "eet": "02:20" },

  // =========================================================================
  // ЕВРОПА — рейсы между крупными хабами
  // =========================================================================
  "lh100-fra-muc": { "flight": "DLH100", "airline": "DLH", "aircraft": "A320", "origin": { "icao": "EDDF", "city": "Frankfurt" }, "destination": { "icao": "EDDM", "city": "Munich" }, "eet": "01:00" },
  "lh101-muc-fra": { "flight": "DLH101", "airline": "DLH", "aircraft": "A320", "origin": { "icao": "EDDM", "city": "Munich" }, "destination": { "icao": "EDDF", "city": "Frankfurt" }, "eet": "01:00" },
  "lh986-fra-ams": { "flight": "DLH986", "airline": "DLH", "aircraft": "A320", "origin": { "icao": "EDDF", "city": "Frankfurt" }, "destination": { "icao": "EHAM", "city": "Amsterdam" }, "eet": "01:15" },
  "lh987-ams-fra": { "flight": "DLH987", "airline": "DLH", "aircraft": "A320", "origin": { "icao": "EHAM", "city": "Amsterdam" }, "destination": { "icao": "EDDF", "city": "Frankfurt" }, "eet": "01:10" },
  "lh1026-fra-cdg": { "flight": "DLH1026", "airline": "DLH", "aircraft": "A320", "origin": { "icao": "EDDF", "city": "Frankfurt" }, "destination": { "icao": "LFPG", "city": "Paris" }, "eet": "01:15" },
  "lh1027-cdg-fra": { "flight": "DLH1027", "airline": "DLH", "aircraft": "A320", "origin": { "icao": "LFPG", "city": "Paris" }, "destination": { "icao": "EDDF", "city": "Frankfurt" }, "eet": "01:10" },
  "ba304-lhr-cdg": { "flight": "BAW304", "airline": "BAW", "aircraft": "A320", "origin": { "icao": "EGLL", "city": "London" }, "destination": { "icao": "LFPG", "city": "Paris" }, "eet": "01:20" },
  "ba305-cdg-lhr": { "flight": "BAW305", "airline": "BAW", "aircraft": "A320", "origin": { "icao": "LFPG", "city": "Paris" }, "destination": { "icao": "EGLL", "city": "London" }, "eet": "01:15" },
  "ba442-lhr-ams": { "flight": "BAW442", "airline": "BAW", "aircraft": "A320", "origin": { "icao": "EGLL", "city": "London" }, "destination": { "icao": "EHAM", "city": "Amsterdam" }, "eet": "01:10" },
  "ba443-ams-lhr": { "flight": "BAW443", "airline": "BAW", "aircraft": "A320", "origin": { "icao": "EHAM", "city": "Amsterdam" }, "destination": { "icao": "EGLL", "city": "London" }, "eet": "01:05" },
  "kl1001-ams-lhr": { "flight": "KLM1001", "airline": "KLM", "aircraft": "B738", "origin": { "icao": "EHAM", "city": "Amsterdam" }, "destination": { "icao": "EGLL", "city": "London" }, "eet": "01:10" },
  "kl1002-lhr-ams": { "flight": "KLM1002", "airline": "KLM", "aircraft": "B738", "origin": { "icao": "EGLL", "city": "London" }, "destination": { "icao": "EHAM", "city": "Amsterdam" }, "eet": "01:05" },
  "af1681-cdg-lhr": { "flight": "AFR1681", "airline": "AFR", "aircraft": "A320", "origin": { "icao": "LFPG", "city": "Paris" }, "destination": { "icao": "EGLL", "city": "London" }, "eet": "01:20" },
  "af1682-lhr-cdg": { "flight": "AFR1682", "airline": "AFR", "aircraft": "A320", "origin": { "icao": "EGLL", "city": "London" }, "destination": { "icao": "LFPG", "city": "Paris" }, "eet": "01:15" },
  "ib3170-mad-lhr": { "flight": "IBE3170", "airline": "IBE", "aircraft": "A320", "origin": { "icao": "LEMD", "city": "Madrid" }, "destination": { "icao": "EGLL", "city": "London" }, "eet": "02:25" },
  "ib3171-lhr-mad": { "flight": "IBE3171", "airline": "IBE", "aircraft": "A320", "origin": { "icao": "EGLL", "city": "London" }, "destination": { "icao": "LEMD", "city": "Madrid" }, "eet": "02:20" },
  "sk401-cph-arn": { "flight": "SAS401", "airline": "SAS", "aircraft": "B738", "origin": { "icao": "EKCH", "city": "Copenhagen" }, "destination": { "icao": "ESSA", "city": "Stockholm" }, "eet": "01:10" },
  "sk402-arn-cph": { "flight": "SAS402", "airline": "SAS", "aircraft": "B738", "origin": { "icao": "ESSA", "city": "Stockholm" }, "destination": { "icao": "EKCH", "city": "Copenhagen" }, "eet": "01:15" }
};

window.AIRLINES_DB = {
  // Япония
  "ANA": { "name": "All Nippon Airways", "icao": "ANA", "iconClass": "si si-ana" },
  "JAL": { "name": "Japan Airlines", "icao": "JAL", "iconClass": "si si-japanairlines" },
  "SKY": { "name": "Skymark Airlines", "icao": "SKY", "iconClass": "" },
  "SFJ": { "name": "StarFlyer", "icao": "SFJ", "iconClass": "" },
  // Россия
  "AFL": { "name": "Aeroflot", "icao": "AFL", "iconClass": "si si-aeroflot" },
  "S7S": { "name": "S7 Airlines", "icao": "SBI", "iconClass": "si si-s7airlines" },
  "PBD": { "name": "Pobeda", "icao": "PBD", "iconClass": "" },
  "SVR": { "name": "Ural Airlines", "icao": "SVR", "iconClass": "" },
  // Европа
  "DLH": { "name": "Lufthansa", "icao": "DLH", "iconClass": "si si-lufthansa" },
  "BAW": { "name": "British Airways", "icao": "BAW", "iconClass": "si si-britishairways" },
  "KLM": { "name": "KLM", "icao": "KLM", "iconClass": "si si-klm" },
  "AFR": { "name": "Air France", "icao": "AFR", "iconClass": "si si-airfrance" },
  "IBE": { "name": "Iberia", "icao": "IBE", "iconClass": "si si-iberia" },
  "SAS": { "name": "SAS", "icao": "SAS", "iconClass": "si si-sas" }
};