// What people are called. A nation is of one of these cultures: the `culture` its `nation(slot)` names, or
// the only one there is.
//
// `leaders` names everyone who leads something, whatever it is: a first name out of `women` or `men`, one as
// often as the other, and a name out of `last`. Those the leaders of the game have the least are drawn first,
// so that a longer list is what it takes for fewer to share one. The same seed gives the same names.

// Those who left together, from everywhere: every nation is of them, for now.
scenario.define_culture(#{
    id: "settlers",
    leaders: #{
        women: [
            "Adaeze", "Aiko", "Amara", "Anouk", "Beatriz", "Dalia", "Elif", "Esther", "Freya", "Hana",
            "Imani", "Ingrid", "Jovana", "Katya", "Leila", "Mei", "Nadia", "Oksana", "Priya", "Rosa",
            "Sana", "Uma", "Wren", "Yara", "Zora"
        ],
        men: [
            "Anders", "Bashir", "Callum", "Chidi", "Dimitri", "Emeka", "Farid", "Gael", "Hugo", "Isandro",
            "Jae", "Kamal", "Lennart", "Milan", "Niko", "Omar", "Quentin", "Samir", "Tomas", "Viktor",
            "Yusuf"
        ],
        last: [
            "Abara", "Achterberg", "Banerjee", "Bellweather", "Castellan", "Cho", "Darzi", "Dufresne",
            "Eklund", "Fairchild", "Farouk", "Galanis", "Haddad", "Halvorsen", "Ibarra", "Ishida",
            "Jankovic", "Kessler", "Kovacs", "Laurent", "Lindqvist", "Maseko", "Moreau", "Nakagawa",
            "Nwosu", "Okonjo", "Orlov", "Pereira", "Petrosyan", "Quispe", "Rahman", "Reyes", "Rousseau",
            "Sandoval", "Sato", "Szabo", "Tanaka", "Thorne", "Toure", "Ueda", "Valdez", "Varga",
            "Whitlock", "Xu", "Yilmaz", "Zielinski"
        ]
    }
});
