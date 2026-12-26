//! Schemi multicolore: un colore per mese (testate/card) e per giorno della settimana.
type C = &'static str;

#[derive(Debug)]
pub struct Scheme {
    pub bg: (C, C),
    pub months: [C; 12],
    /// testate Lun..Dom
    pub days: [C; 7],
    pub ink: C,
    pub head_fg: C,
    pub cell: C,
    /// fondo celle del weekend
    pub weekend: C,
    pub sat: C,
    pub sun: C,
    /// filetti e bordi
    pub trim: C,
}

const RAINBOW: [C; 12] = ["#2563EB", "#7C3AED", "#059669", "#65A30D", "#D97706", "#EA580C", "#DC2626", "#DB2777", "#C026D3", "#B45309", "#0F766E", "#B91C1C"];
const PASTEL: [C; 12] = ["#A9CCF5", "#D7BDF2", "#B6E3C6", "#D5EBA8", "#FFE39A", "#FFC9A0", "#FFB3B3", "#FFB8D9", "#E9BDF5", "#F0CFA8", "#A8E0D8", "#F5B5B5"];
const SEASONS: [C; 12] = ["#3B6EA8", "#3B6EA8", "#3F9B57", "#3F9B57", "#3F9B57", "#E08A1E", "#E08A1E", "#E08A1E", "#A4471F", "#A4471F", "#A4471F", "#3B6EA8"];
const FIRE: [C; 12] = ["#B91C1C", "#B7860B", "#991B1B", "#A16207", "#C2161B", "#B7860B", "#9F1239", "#A16207", "#B91C1C", "#B7860B", "#7F1D1D", "#A16207"];
const NIGHT: [C; 12] = ["#D4A72C", "#2E9BD6", "#D4A72C", "#2E9BD6", "#D4A72C", "#2E9BD6", "#D4A72C", "#2E9BD6", "#D4A72C", "#2E9BD6", "#D4A72C", "#2E9BD6"];
const VIOLET: [C; 12] = ["#4338CA", "#5B21B6", "#6D28D9", "#7E22CE", "#4F46E5", "#2563EB", "#1D4ED8", "#3730A3", "#6D28D9", "#7C3AED", "#4338CA", "#1E40AF"];
const SPRING: [C; 12] = ["#2F9E67", "#E45B99", "#5A9E3D", "#F08C4B", "#3E9BB5", "#CE5DA6", "#66A83B", "#E36C5A", "#2A9D8F", "#D481B8", "#7BB33A", "#E2577C"];
const SUMMER: [C; 12] = ["#E85D3F", "#E9A120", "#00A6A6", "#F26B5B", "#D99318", "#2B9FD1", "#F07C29", "#17A398", "#E04D6B", "#E8B62D", "#268BC4", "#EC6B45"];
const AUTUMN: [C; 12] = ["#B45309", "#9A3412", "#7C2D12", "#A16207", "#C2410C", "#854D0E", "#9F1239", "#B45309", "#78350F", "#A16207", "#7F1D1D", "#92400E"];
const WINTER: [C; 12] = ["#1E40AF", "#0E7490", "#3B82F6", "#4338CA", "#0369A1", "#1D4ED8", "#155E75", "#4F46E5", "#2563EB", "#0C4A6E", "#3730A3", "#1E3A8A"];
const FESTIVE: [C; 12] = ["#B91C1C", "#15803D", "#B45309", "#991B1B", "#166534", "#A16207", "#DC2626", "#047857", "#C2410C", "#7F1D1D", "#15803D", "#B45309"];
const CANDY: [C; 12] = ["#FF8FA3", "#FFC078", "#F2E059", "#8CE99A", "#66D9E8", "#74C0FC", "#B197FC", "#F783AC", "#FF8787", "#FFC078", "#63E6BE", "#A5D8FF"];
const NEON2: [C; 12] = ["#FF2BD1", "#00F0FF", "#C6FF3D", "#FF9F1C", "#9B5DE5", "#00F5D4", "#F15BB5", "#FEE440", "#00BBF9", "#FF4D6D", "#B8FF3D", "#FF6B9D"];
const JEWEL: [C; 12] = ["#C9184A", "#7209B7", "#2A9D8F", "#E9C46A", "#F77F00", "#3A86FF", "#D62828", "#9B5DE5", "#06D6A0", "#F4A261", "#4361EE", "#E63946"];

pub static SCHEMES: [Scheme; 16] = [
    // 0 arcobaleno
    Scheme { bg: ("#FFFFFF", "#F4F6FB"), months: RAINBOW, days: ["#2563EB", "#0891B2", "#059669", "#65A30D", "#D97706", "#EA580C", "#DC2626"], ink: "#1F2937", head_fg: "#FFFFFF", cell: "#FFFFFF", weekend: "#FFF1E6", sat: "#C2410C", sun: "#C81E1E", trim: "#CBD5E1" },
    // 1 geometrico
    Scheme { bg: ("#FFFDF8", "#FFF6EA"), months: ["#0F766E", "#E4572E", "#0F766E", "#E4572E", "#0F766E", "#E4572E", "#0F766E", "#E4572E", "#0F766E", "#E4572E", "#0F766E", "#E4572E"], days: ["#0F766E", "#0F766E", "#0F766E", "#0F766E", "#0F766E", "#E4572E", "#E4572E"], ink: "#17252A", head_fg: "#FFFFFF", cell: "#FFFFFF", weekend: "#FDE4DC", sat: "#C2410C", sun: "#B91C1C", trim: "#E4572E" },
    // 2 festa pastello
    Scheme { bg: ("#FFF7FB", "#F2F8FF"), months: PASTEL, days: ["#A9CCF5", "#A8E0D8", "#B6E3C6", "#D5EBA8", "#FFE39A", "#FFC9A0", "#FFB3B3"], ink: "#3B2F4A", head_fg: "#2D2340", cell: "#FFFFFF", weekend: "#FFF0F6", sat: "#7A4FB0", sun: "#C43D74", trim: "#E7C6E0" },
    // 3 rosso/oro
    Scheme { bg: ("#FFF9EC", "#FBEBC4"), months: FIRE, days: ["#8A1C1C", "#8A1C1C", "#8A1C1C", "#8A1C1C", "#8A1C1C", "#B7860B", "#C2161B"], ink: "#3A1208", head_fg: "#FFE9A8", cell: "#FFFDF6", weekend: "#FCE8B8", sat: "#8A5A00", sun: "#B91C1C", trim: "#C99A18" },
    // 4 stagioni
    Scheme { bg: ("#F7FBF3", "#FFF6EC"), months: SEASONS, days: ["#3F9B57", "#3F9B57", "#3B6EA8", "#3B6EA8", "#E08A1E", "#A4471F", "#C2416B"], ink: "#23301F", head_fg: "#FFFFFF", cell: "#FFFFFF", weekend: "#FDF0D5", sat: "#A4471F", sun: "#C2416B", trim: "#B7D3A8" },
    // 5 pastello split
    Scheme { bg: ("#FDF4FF", "#EFFBF6"), months: PASTEL, days: ["#D7BDF2", "#A9CCF5", "#A8E0D8", "#B6E3C6", "#FFE39A", "#FFC9A0", "#FFB8D9"], ink: "#33304A", head_fg: "#2B2842", cell: "#FFFFFF", weekend: "#FFF4DA", sat: "#A0521C", sun: "#C0355F", trim: "#C9D8EE" },
    // 6 notte oro/azzurro
    Scheme { bg: ("#0D1220", "#161F36"), months: NIGHT, days: ["#2E9BD6", "#2E9BD6", "#2E9BD6", "#2E9BD6", "#2E9BD6", "#D4A72C", "#D4A72C"], ink: "#EEF2FA", head_fg: "#0D1220", cell: "#1B2440", weekend: "#2C2A33", sat: "#7FD0FF", sun: "#F2C94C", trim: "#8C7430" },
    // 7 viola/blu
    Scheme { bg: ("#EDE9FE", "#DBEAFE"), months: VIOLET, days: ["#2563EB", "#3B5BDB", "#4F46E5", "#5B3FD6", "#6D28D9", "#7E22CE", "#9333EA"], ink: "#1E1B4B", head_fg: "#FFFFFF", cell: "#FFFFFF", weekend: "#EBE4FF", sat: "#6D28D9", sun: "#BE185D", trim: "#A5B4FC" },
    // 8 primavera fiori
    Scheme { bg: ("#F3FBF2", "#FFF3F8"), months: SPRING, days: ["#2F9E67", "#3E9BB5", "#66A83B", "#7BB33A", "#E45B99", "#CE5DA6", "#E2577C"], ink: "#21382B", head_fg: "#FFFFFF", cell: "#FFFFFF", weekend: "#EAF8E4", sat: "#2E8B57", sun: "#D6336C", trim: "#93C9A4" },
    // 9 estate solare
    Scheme { bg: ("#FFFBF0", "#EAF9FA"), months: SUMMER, days: ["#E85D3F", "#E9A120", "#F07C29", "#E04D6B", "#2B9FD1", "#00A6A6", "#17A398"], ink: "#3B2B17", head_fg: "#FFFFFF", cell: "#FFFDF8", weekend: "#FFF0D6", sat: "#C25E00", sun: "#D63D3D", trim: "#F0C674" },
    // 10 autunno caldo
    Scheme { bg: ("#FFF8EF", "#F7EBDD"), months: AUTUMN, days: ["#7C2D12", "#A16207", "#B45309", "#854D0E", "#9A3412", "#C2410C", "#9F1239"], ink: "#3A2112", head_fg: "#FFF3DC", cell: "#FFFCF5", weekend: "#FCE7CE", sat: "#9A3412", sun: "#991B1B", trim: "#D4A373" },
    // 11 inverno gelo
    Scheme { bg: ("#F2F7FF", "#EBF4FB"), months: WINTER, days: ["#1E3A8A", "#1E40AF", "#0369A1", "#0E7490", "#155E75", "#4338CA", "#4F46E5"], ink: "#162642", head_fg: "#FFFFFF", cell: "#FFFFFF", weekend: "#E2F0FA", sat: "#0369A1", sun: "#4338CA", trim: "#9EC5E8" },
    // 12 festa natalizia
    Scheme { bg: ("#FFF9F1", "#F2FBF3"), months: FESTIVE, days: ["#15803D", "#166534", "#047857", "#B45309", "#A16207", "#B91C1C", "#DC2626"], ink: "#2E1A12", head_fg: "#FFF6DC", cell: "#FFFDF6", weekend: "#FBEBD4", sat: "#15803D", sun: "#B91C1C", trim: "#D4AF37" },
    // 13 pastello caramella
    Scheme { bg: ("#FFF7FB", "#F4FBFF"), months: CANDY, days: ["#A0C4FF", "#9BF6FF", "#CAFFBF", "#FDFFB6", "#FFD6A5", "#FFB3C1", "#BDB2FF"], ink: "#3B2F4A", head_fg: "#2D2340", cell: "#FFFFFF", weekend: "#FFF0F6", sat: "#A0521C", sun: "#C0355F", trim: "#E2C6E8" },
    // 14 neon arcade
    Scheme { bg: ("#090714", "#14102B"), months: NEON2, days: ["#00F0FF", "#FF2BD1", "#C6FF3D", "#FF9F1C", "#9B5DE5", "#00F5D4", "#F15BB5"], ink: "#F2F2FF", head_fg: "#0B0B1E", cell: "#161B33", weekend: "#241B3D", sat: "#00F0FF", sun: "#FF2BD1", trim: "#C6FF3D" },
    // 15 scuro gioiello
    Scheme { bg: ("#101321", "#1C162B"), months: JEWEL, days: ["#2A9D8F", "#3A86FF", "#E9C46A", "#F4A261", "#C9184A", "#7209B7", "#E63946"], ink: "#EDF0FA", head_fg: "#FFFFFF", cell: "#1B2236", weekend: "#2B2338", sat: "#4DD0E1", sun: "#FF8A80", trim: "#6C7A99" },
];
