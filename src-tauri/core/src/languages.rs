//! Turns the "es" that sites use into the "spa" that MP4 needs. With two letters, players show the language as unknown.

const LONG: &str = "aa aar ab abk ae ave af afr ak aka am amh an arg ar ara as asm av ava ay aym az aze ba bak be bel bg bul bh bih bi bis bm bam bn ben bo bod br bre bs bos \
ca cat ce che ch cha co cos cr cre cs ces cu chu cv chv cy cym da dan de deu dv div dz dzo ee ewe el ell en eng eo epo es spa et est eu eus fa fas ff ful fi fin fj fij fo fao fr fra fy fry \
ga gle gd gla gl glg gn grn gu guj gv glv ha hau he heb hi hin ho hmo hr hrv ht hat hu hun hy hye hz her ia ina id ind ie ile ig ibo ii iii ik ipk in ind io ido is isl it ita iu iku iw heb \
ja jpn ji yid jv jav ka kat kg kon ki kik kj kua kk kaz kl kal km khm kn kan ko kor kr kau ks kas ku kur kv kom kw cor ky kir la lat lb ltz lg lug li lim ln lin lo lao lt lit lu lub lv lav \
mg mlg mh mah mi mri mk mkd ml mal mn mon mr mar ms msa mt mlt my mya na nau nb nob nd nde ne nep ng ndo nl nld nn nno no nor nr nbl nv nav ny nya oc oci oj oji om orm or ori os oss \
pa pan pi pli pl pol ps pus pt por qu que rm roh rn run ro ron ru rus rw kin sa san sc srd sd snd se sme sg sag si sin sk slk sl slv sm smo sn sna so som sq sqi sr srp ss ssw st sot su sun sv swe sw swa \
ta tam te tel tg tgk th tha ti tir tk tuk tl tgl tn tsn to ton tr tur ts tso tt tat tw twi ty tah ug uig uk ukr ur urd uz uzb ve ven vi vie vo vol wa wln wo wol xh xho yi yid yo yor za zha zh zho zu zul";

/// The three-letter code of a language: "es-419" gives "spa" and "yue" stays the same. Anything else gives "und".
pub fn long(code: &str) -> &str {
    let short = code.split(['-', '_']).next().unwrap_or_default();
    let mut words = LONG.split_whitespace();
    while let (Some(two), Some(three)) = (words.next(), words.next()) {
        if two == short {
            return three;
        }
    }
    if short.len() == 3 { short } else { "und" }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn languages_have_three_letters() {
        assert_eq!(["es-419", "en", "yue", "zh-Hans", "iw", "es-3pK74FgVxOs", ""].map(long), ["spa", "eng", "yue", "zho", "heb", "spa", "und"]);
        let words: Vec<&str> = LONG.split_whitespace().collect();
        assert!(words.chunks(2).all(|pair| pair[0].len() == 2 && pair[1].len() == 3));
    }
}
