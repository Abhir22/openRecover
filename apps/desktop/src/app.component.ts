import { CommonModule } from '@angular/common';
import { Component, computed, signal } from '@angular/core';
import { FormsModule } from '@angular/forms';
import { buildGallery, loadGalleryPreviews, recoveryOutcome, type GalleryCategory, type GalleryItem } from './gallery.mjs';

type Screen = 'Dashboard'|'Cases'|'Devices'|'Acquisition'|'Images'|'Lab'|'Scan'|'Recovered'|'Filesystem'|'Reports';
type GalleryFilter = 'all'|GalleryCategory;
interface CaseRecord { id:number; name:string; description?:string; created_utc:string; updated_utc:string }
interface DiscoveredDevice { device_id:string; manufacturer?:string; model?:string; android_version?:string; usb_state?:string; adb_authorized:boolean; connection_status:string; storage?:Array<{path:string;capacity_bytes?:number;available_bytes?:number}> }
interface DevicesResponse { adb_path?:string; adb_version?:string; devices?:DiscoveredDevice[] }
interface Snapshot { case:CaseRecord; devices:unknown[]; acquisitions:Record<string,unknown>[]; acquired_files?:Record<string,unknown>[]; images:Record<string,unknown>[]; scans:Record<string,unknown>[]; recovered_files:Record<string,unknown>[]; activity:Record<string,unknown>[] }

@Component({selector:'openrecover-root', standalone:true, imports:[CommonModule,FormsModule], templateUrl:'./app.component.html'})
export class AppComponent {
  readonly screens:Screen[]=['Dashboard','Cases','Devices','Acquisition','Images','Lab','Scan','Recovered','Filesystem','Reports'];
  readonly screen=signal<Screen>('Dashboard'); readonly cases=signal<CaseRecord[]>([]); readonly snapshot=signal<Snapshot|null>(null);
  readonly result=signal<unknown>(null); readonly error=signal(''); readonly busy=signal(false); readonly selectedCaseId=signal<number|null>(null);
  readonly discoveredDevices=signal<DiscoveredDevice[]>([]); readonly adbPath=signal(''); readonly devicesChecked=signal(false);
  readonly recycleBins=signal<string[]>([]);
  readonly gallery=signal<GalleryItem[]>([]);
  readonly galleryFilter=signal<GalleryFilter>('all');
  readonly gallerySearch=signal('');
  readonly galleryLoading=signal(false);
  readonly operationWarnings=signal<string[]>([]);
  readonly recoveryNotice=signal('');
  readonly recoveryPartial=signal(false);
  readonly recoveryOutput=signal('');
  readonly recoveryManifest=signal('');
  readonly persistedScanWarnings=computed(()=>{
    const warnings=(this.snapshot()?.scans??[]).flatMap(scan=>Array.isArray(scan['warnings'])?scan['warnings'].map(value=>String(value)):[]);
    return [...new Set(warnings)].filter(warning=>!this.operationWarnings().includes(warning));
  });
  readonly previewItem=signal<GalleryItem|null>(null);
  readonly deletedGalleryCount=computed(()=>this.gallery().filter(i=>i.category==='deleted').length);
  readonly cacheGalleryCount=computed(()=>this.gallery().filter(i=>i.category==='cache').length);
  readonly carvedGalleryCount=computed(()=>this.gallery().filter(i=>i.category==='carved').length);
  readonly storageGalleryCount=computed(()=>this.gallery().filter(i=>i.category==='storage').length);
  readonly filteredGallery=computed(()=>{
    const f=this.galleryFilter();
    const all=this.gallery();
    const search=this.gallerySearch().trim().toLowerCase();
    return all.filter(i=>(f==='all'||i.category===f)&&(!search||[i.title,i.originalPath,i.sourcePath,i.path].some(value=>value.toLowerCase().includes(search))));
  });
  readonly totals=computed(()=>({cases:this.cases().length,images:this.gallery().length,scans:this.snapshot()?.scans.length??0,recovered:(this.snapshot()?.recovered_files.length??0)+(this.snapshot()?.acquired_files?.length??0)}));
  readonly adbUnavailable=computed(()=>this.error().toLowerCase().includes('adb executable not found'));
  readonly errorTitle=computed(()=>this.adbUnavailable()?'ADB is not installed':'Operation unavailable');
  readonly errorMessage=computed(()=>this.adbUnavailable()
    ? 'Install the official Android SDK Platform-Tools, add its folder to PATH, restart OpenRecover, and verify `adb version` in a terminal.'
    : this.cleanRemoteError(this.error()));
  newCaseName=''; newCaseDescription=''; imagePath=''; outputPath=''; labPath=''; deviceId=''; mediaType='all'; maxMib=256; authorization=true;
  private galleryGeneration=0;
  private pendingOperations=0;
  private recoveryRunning=false;
  constructor(){void this.initializeWorkspace()}
  async initializeWorkspace(){
    try{
      const defaults=await window.openRecover.defaultPaths?.();
      if(defaults){
        if(!this.outputPath)this.outputPath=defaults.defaultOutput;
        this.recycleBins.set(defaults.recycleBins??[]);
      }
    }catch{}
    await this.refreshCases();
    await this.discoverPhones();
  }
  async invoke(operation:OpenRecoverOperation,payload:Record<string,unknown>={},isCurrent:()=>boolean=()=>true):Promise<unknown>{
    this.pendingOperations++;this.busy.set(true);
    if(isCurrent())this.error.set('');
    try{
      const value=await window.openRecover.invoke(operation,payload);
      if(isCurrent())this.result.set(value);
      return value;
    }catch(cause){
      if(isCurrent())this.error.set(cause instanceof Error?cause.message:String(cause));
      throw cause;
    }finally{this.pendingOperations--;this.busy.set(this.pendingOperations>0||this.recoveryRunning)}
  }
  async refreshCases(){try{let rows=await this.invoke('cases.list') as CaseRecord[];if(!rows.length){const created=await this.invoke('cases.create',{name:'Default Recovery Case',description:'Phone & laptop media recovery workspace'}) as CaseRecord;rows=[created]}this.cases.set(rows);const active=rows.some(row=>row.id===this.selectedCaseId())?this.selectedCaseId():rows[0]?.id;if(active)await this.selectCase(active)}catch{}}
  async selectCase(id:number){
    const generation=++this.galleryGeneration;
    const isCurrent=()=>generation===this.galleryGeneration&&this.selectedCaseId()===id;
    this.selectedCaseId.set(id);
    this.snapshot.set(null);
    this.gallery.set([]);
    this.previewItem.set(null);
    this.galleryLoading.set(false);
    this.clearRecoveryOutcome();
    if(!id)return false;
    try{
      const snap=await this.invoke('cases.snapshot',{caseId:id},isCurrent) as Snapshot;
      if(!isCurrent())return false;
      this.snapshot.set(snap);
      void this.hydrateGallery(snap,isCurrent);
      return true;
    }catch{
      return false;
    }
  }
  async hydrateGallery(snap:Snapshot,isCurrent:()=>boolean){
    const items=buildGallery(snap);
    this.gallery.set(items);
    if(!window.openRecover.readImageDataUrl)return;
    this.galleryLoading.set(true);
    try{
      await loadGalleryPreviews(items,path=>window.openRecover.readImageDataUrl!(path),isCurrent,rows=>this.gallery.set(rows));
    }finally{
      if(isCurrent())this.galleryLoading.set(false);
    }
  }
  previewFailed(item:GalleryItem){
    item.dataUrl=null;
    this.gallery.set([...this.gallery()]);
    if(this.previewItem()?.id===item.id)this.previewItem.set({...item});
  }
  async createCase(){if(!this.newCaseName.trim())return;try{const created=await this.invoke('cases.create',{name:this.newCaseName.trim(),description:this.newCaseDescription.trim()||undefined}) as CaseRecord;this.newCaseName='';this.newCaseDescription='';await this.refreshCases();await this.selectCase(created.id)}catch{}}
  async chooseFile(){this.imagePath=await window.openRecover.selectFile()??this.imagePath}
  async chooseSourceDirectory(){this.imagePath=await window.openRecover.selectDirectory()??this.imagePath}
  async chooseDirectory(target:'output'|'lab'){const path=await window.openRecover.selectDirectory();if(path&&target==='output')this.outputPath=path;if(path&&target==='lab')this.labPath=path}
  useRecycleBin(binPath:string){this.imagePath=binPath}
  async scanRecycleBinNow(binPath:string){
    this.imagePath=binPath;
    this.mediaType='all';
    await this.scan();
  }
  async scanLaptopFolderNow(){
    const dir=await window.openRecover.selectDirectory();
    if(!dir)return;
    this.imagePath=dir;
    this.mediaType='all';
    await this.scan();
  }
  async discoverPhones(){
    try{
      const res=await this.invoke('devices.list') as DevicesResponse;
      this.devicesChecked.set(true);
      this.adbPath.set(res?.adb_path??'');
      const list=res?.devices??[];
      this.discoveredDevices.set(list);
      const preferred=list.find(d=>d.adb_authorized)??list[0];
      if(preferred&&!this.deviceId)this.deviceId=preferred.device_id;
    }catch{}
  }
  async scanConnectedPhoneNow(serial?:string){
    if(this.busy())return;
    if(serial)this.deviceId=serial;
    this.authorization=true;
    if(!this.deviceId){
      await this.discoverPhones();
    }
    await this.acquire();
  }
  selectPhoneForRecovery(serial:string){void this.scanConnectedPhoneNow(serial)}
  async reveal(filePath:string){try{await window.openRecover.revealFile?.(filePath)}catch(cause){this.error.set(cause instanceof Error?cause.message:String(cause))}}
  async run(operation:OpenRecoverOperation,payload:Record<string,unknown>={}){if(operation==='devices.list'){await this.discoverPhones();return}try{await this.invoke(operation,payload)}catch{}}
  async scan(){
    if(this.busy()||this.recoveryRunning)return;
    this.recoveryRunning=true;this.busy.set(true);
    this.clearRecoveryOutcome();
    const caseId=this.selectedCaseId();
    try{
      const scanResult=await this.invoke('scan.run',{image:this.imagePath,output:this.outputPath,mediaType:this.mediaType,maxMib:this.maxMib,caseId:caseId??undefined});
      if(caseId&&this.selectedCaseId()===caseId&&await this.selectCase(caseId)){
        this.galleryFilter.set('all');this.gallerySearch.set('');this.screen.set('Images');
      }
      this.showRecoveryOutcome(scanResult);
    }catch{}finally{this.recoveryRunning=false;this.busy.set(this.pendingOperations>0)}
  }
  async acquire(){
    if(this.busy()||this.recoveryRunning)return;
    if(!this.authorization||!this.outputPath){this.error.set('Choose a destination and confirm authorization before acquiring phone files.');return}
    this.recoveryRunning=true;this.busy.set(true);
    this.clearRecoveryOutcome();
    try{
      const created=await this.invoke('cases.create',{name:`Phone Recovery ${new Date().toLocaleString()}`,description:'Accessible trash, cache and orphaned phone media; deletion status varies.'}) as CaseRecord;
      this.cases.set([...this.cases(),created]);
      await this.selectCase(created.id);
      const acquisition=await this.invoke('acquire.run',{device:this.deviceId||undefined,destination:this.outputPath,authorize:this.authorization,caseId:created.id});
      if(await this.selectCase(created.id)){
        this.galleryFilter.set('all');this.gallerySearch.set('');this.screen.set('Images');
      }
      this.showRecoveryOutcome(acquisition);
    }catch{}finally{this.recoveryRunning=false;this.busy.set(this.pendingOperations>0)}
  }
  private showRecoveryOutcome(value:unknown){
    const outcome=recoveryOutcome(value);
    this.operationWarnings.set(outcome.warnings);
    this.recoveryPartial.set(outcome.partial);
    this.recoveryOutput.set(outcome.output);
    this.recoveryManifest.set(outcome.manifest);
    this.recoveryNotice.set(`${outcome.partial?'Scan finished with limitations. Review failed and skipped items below.':'Scan completed.'} Known folder paths are recreated inside the output folder. Original paths may be unknown for carved files.`);
  }
  private clearRecoveryOutcome(){this.operationWarnings.set([]);this.recoveryNotice.set('');this.recoveryPartial.set(false);this.recoveryOutput.set('');this.recoveryManifest.set('')}
  format(value:unknown){return JSON.stringify(value,null,2)}
  private cleanRemoteError(value:string){return value.replace(/^Error invoking remote method ['"]openrecover:invoke['"]:\s*/i,'').replace(/^(Error:\s*)+/i,'')}
}
