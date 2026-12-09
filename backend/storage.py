"""Bounded content-addressed upload staging; filenames are display metadata only."""
import asyncio
import hashlib
import os
from pathlib import Path
import shutil
import struct
import uuid

DATA_ROOT = Path(__file__).resolve().parent / "data"

class BlobStoreManager:
    MAX_BYTES = 64 * 1024 * 1024
    def __init__(self, data_root=DATA_ROOT):
        self.data_root = Path(data_root).resolve()
        self.blobs_dir = str(self.data_root / "blobs")
        self.tmp_dir = self.data_root / "tmp"
        for path in (Path(self.blobs_dir),self.tmp_dir):
            path.mkdir(parents=True,exist_ok=True,mode=0o700)
            if path.is_symlink() or not path.resolve().is_relative_to(self.data_root):
                raise ValueError("Unsafe storage directory")
        self._uploads = asyncio.Semaphore(2)

    def upload_slot(self):
        return self._uploads

    def new_upload(self):
        return Upload(self)

    def get_full_path(self, rel_path):
        parts = Path(rel_path).parts
        if len(parts)!=3 or parts[0]!="blobs" or len(parts[2])!=64 or any(c not in "0123456789abcdef" for c in parts[2]) or parts[1]!=parts[2][:2]:
            raise ValueError("Invalid blob path")
        target = (self.data_root / rel_path).resolve()
        if not target.is_relative_to(self.data_root / "blobs"):
            raise ValueError("Blob path escapes storage")
        return str(target)

    def commit_bytes(self,data,mime_type,display_filename):
        upload = self.new_upload()
        try:
            for offset in range(0,len(data),256*1024):
                upload.write(data[offset:offset+256*1024])
            return upload.commit(mime_type,display_filename)
        finally:
            upload.close()

class Upload:
    def __init__(self,store):
        self.store,self.size = store,0
        self.path = store.tmp_dir / (str(uuid.uuid4())+".part")
        fd = os.open(self.path,os.O_WRONLY|os.O_CREAT|os.O_EXCL,0o600)
        self.file = os.fdopen(fd,"wb")
        self.digest = hashlib.sha256()
        self.head = bytearray()

    def write(self,data):
        if len(data)>256*1024 or self.size+len(data)>self.store.MAX_BYTES:
            raise ValueError("Upload limit exceeded")
        if shutil.disk_usage(self.store.data_root).free < len(data)+128*1024*1024:
            raise ValueError("Insufficient disk space")
        self.head.extend(data[:max(0,4096-len(self.head))])
        self.digest.update(data)
        self.file.write(data)
        self.size += len(data)

    def commit(self,mime,filename):
        # Only formats with a bounded validator are accepted by this RPC.
        if mime == "image/png":
            if len(self.head)<24 or self.head[:8]!=b'\x89PNG\r\n\x1a\n' or self.head[12:16]!=b'IHDR':
                raise ValueError("Invalid PNG")
            width,height = struct.unpack('>II',self.head[16:24])
            if not 0<width<=8192 or not 0<height<=8192 or width*height>16_000_000:
                raise ValueError("Image dimensions exceed limit")
        elif mime in ("text/plain","text/markdown","application/json"):
            self.head.decode("utf-8")
            if b'\0' in self.head:
                raise ValueError("Invalid text")
        elif mime != "application/octet-stream":
            raise ValueError("Unsupported media validation; upload as inert attachment")
        self.file.flush()
        os.fsync(self.file.fileno())
        self.file.close()
        digest = self.digest.hexdigest()
        rel = f"blobs/{digest[:2]}/{digest}"
        dest = Path(self.store.get_full_path(rel))
        dest.parent.mkdir(exist_ok=True,mode=0o700)
        if dest.parent.is_symlink() or not dest.parent.resolve().is_relative_to(Path(self.store.blobs_dir)):
            raise ValueError("Unsafe blob directory")
        os.replace(self.path,dest)
        return {"sha256":digest,"rel_path":rel,"mime_type":mime,"byte_size":self.size,"display_filename":filename}

    def close(self):
        self.file.close()
        self.path.unlink(missing_ok=True)
