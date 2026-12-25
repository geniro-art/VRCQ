// Shared by the app and the installer. Japanese and English stay at the call
// site. The other languages are looked up by the English text, so the compiler
// reports a phrase without a translation.
type Translation = readonly [ko:string, zh:string, es:string, pt:string]
const languages:Record<Locale,string>={
 ja:'日本語',en:'English',ko:'한국어',zh:'简体中文',es:'Español',pt:'Português'
}
const isLocale=(code:string):code is Locale=>Object.hasOwn(languages,code)
function systemLocale():Locale{
 const code=navigator.language.split('-')[0].toLowerCase()
 return isLocale(code)?code:'en'
}
function translate(locale:Locale,ja:string,en:string,[ko,zh,es,pt]:Translation,values:(string|number)[]){
 const text={ja,en,ko,zh,es,pt}[locale]
 return values.length?text.replace(/\{(\d)\}/g,(_,i)=>String(values[Number(i)])):text
}
