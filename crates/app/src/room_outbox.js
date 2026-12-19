const databaseName = "e6paint-room-outbox";
const storeName = "updates";

function openDatabase() {
    return new Promise((resolve, reject) => {
        const request = indexedDB.open(databaseName, 1);
        request.onupgradeneeded = () => {
            const store = request.result.createObjectStore(storeName, { keyPath: ["room", "id"] });
            store.createIndex("room", "room");
        };
        request.onerror = () => reject(request.error);
        let blocked = false;
        request.onblocked = () => {
            blocked = true;
            reject(new Error("Room edit storage is blocked by another tab"));
        };
        request.onsuccess = () => {
            const db = request.result;
            if (blocked) {
                db.close();
            } else {
                resolve(db);
            }
        };
    });
}

async function transaction(mode, issue) {
    const db = await openDatabase();
    try {
        return await new Promise((resolve, reject) => {
            const tx = mode === "readwrite"
                ? db.transaction(storeName, mode, { durability: "strict" })
                : db.transaction(storeName, mode);
            tx.onabort = () => reject(tx.error ?? new Error("Room edit transaction aborted"));
            let result;
            tx.oncomplete = () => resolve(result?.result);
            try {
                result = issue(tx.objectStore(storeName));
            } catch (error) {
                tx.abort();
                reject(error);
            }
        });
    } finally {
        db.close();
    }
}

export function readRoomOutbox(room) {
    return transaction("readonly", store => store.index("room").getAll(room));
}

export function appendRoomOutbox(room, id, bytes) {
    // The Rust slice is only borrowed for the synchronous portion of this call.
    const data = bytes.slice();
    return transaction("readwrite", store => store.add({ room, id, data }));
}

export function pruneRoomOutbox(room, ids) {
    return transaction("readwrite", store => {
        for (const id of ids) store.delete([room, id]);
    });
}
